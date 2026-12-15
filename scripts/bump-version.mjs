#!/usr/bin/env node
/**
 * 同步 package.json / package-lock.json / tauri.conf.json / Cargo.toml / Cargo.lock 的版本号，
 * 并在发版时做前置校验（工作区、分支、tag、本地 CI）、等远端 CI 通过后再打 tag、原子推送、断点续推。
 *
 * 用法:
 *   node scripts/bump-version.mjs patch|minor|major
 *   node scripts/bump-version.mjs 1.2.3[-rc.1]
 *   node scripts/bump-version.mjs patch --git-tag [--push] [--skip-ci] [--allow-branch] [--dry-run]
 *   node scripts/bump-version.mjs --check
 *
 * 注意: npm 会吞掉 --tag，请用 --git-tag，或 npm run release:patch|minor|major。
 */
import { execFileSync, execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const paths = {
  pkg: join(root, "package.json"),
  lock: join(root, "package-lock.json"),
  tauri: join(root, "src-tauri", "tauri.conf.json"),
  cargo: join(root, "src-tauri", "Cargo.toml"),
  cargoLock: join(root, "src-tauri", "Cargo.lock"),
};

const VERSION_FILES = [
  "package.json",
  "package-lock.json",
  "src-tauri/tauri.conf.json",
  "src-tauri/Cargo.toml",
  "src-tauri/Cargo.lock",
];
const VERSION_FILE_SET = new Set(VERSION_FILES);

const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.-]+)?$/;
const CARGO_LOCK_VERSION_RE =
  /^\[\[package\]\]\r?\nname = "only-mini-tool"\r?\nversion = "([^"]+)"/m;

const FLAG_CHECK = "--check";
const FLAG_GIT_TAG = "--git-tag";
/** @deprecated npm 会吞掉此 flag；保留给 node/mise 直调 */
const FLAG_TAG_ALIAS = "--tag";
const FLAG_PUSH = "--push";
const FLAG_SKIP_CI = "--skip-ci";
const FLAG_ALLOW_BRANCH = "--allow-branch";
const FLAG_DRY_RUN = "--dry-run";
const KNOWN_FLAGS = new Set([
  FLAG_CHECK,
  FLAG_GIT_TAG,
  FLAG_TAG_ALIAS,
  FLAG_PUSH,
  FLAG_SKIP_CI,
  FLAG_ALLOW_BRANCH,
  FLAG_DRY_RUN,
]);

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function writeJson(path, data) {
  writeFileSync(path, `${JSON.stringify(data, null, 2)}\n`, "utf8");
}

function readVersions() {
  const pkg = readJson(paths.pkg);
  const lock = readJson(paths.lock);
  const tauri = readJson(paths.tauri);
  const cargoText = readFileSync(paths.cargo, "utf8");
  const cargoMatch = cargoText.match(/^\[package\][^[]*?^version\s*=\s*"([^"]+)"/ms);
  if (!cargoMatch) {
    throw new Error("无法在 src-tauri/Cargo.toml 的 [package] 段解析 version");
  }
  const cargoLockText = readFileSync(paths.cargoLock, "utf8");
  const cargoLockMatch = cargoLockText.match(CARGO_LOCK_VERSION_RE);
  if (!cargoLockMatch) {
    throw new Error("无法在 src-tauri/Cargo.lock 中解析 only-mini-tool 的 version");
  }
  return {
    pkg: pkg.version,
    lockRoot: lock.version,
    lockPkg: lock.packages?.[""]?.version,
    tauri: tauri.version,
    cargo: cargoMatch[1],
    cargoLock: cargoLockMatch[1],
  };
}

function assertConsistent(versions = readVersions()) {
  const set = new Set([
    versions.pkg,
    versions.lockRoot,
    versions.lockPkg,
    versions.tauri,
    versions.cargo,
    versions.cargoLock,
  ]);
  if (set.size !== 1 || [...set][0] == null) {
    console.error("版本不一致：");
    console.error(`  package.json:              ${versions.pkg}`);
    console.error(`  package-lock.json (root):  ${versions.lockRoot}`);
    console.error(`  package-lock.json (""):    ${versions.lockPkg}`);
    console.error(`  tauri.conf.json:           ${versions.tauri}`);
    console.error(`  Cargo.toml:                ${versions.cargo}`);
    console.error(`  Cargo.lock:                ${versions.cargoLock}`);
    process.exit(1);
  }
  return versions.pkg;
}

function bumpSemver(current, level) {
  const m = current.match(SEMVER_RE);
  if (!m) {
    throw new Error(`当前版本不是合法 SemVer：${current}`);
  }
  let major = Number(m[1]);
  let minor = Number(m[2]);
  let patch = Number(m[3]);
  if (level === "major") {
    major += 1;
    minor = 0;
    patch = 0;
  } else if (level === "minor") {
    minor += 1;
    patch = 0;
  } else if (level === "patch") {
    patch += 1;
  } else {
    throw new Error(`未知 bump 级别：${level}`);
  }
  return `${major}.${minor}.${patch}`;
}

function normalizeVersion(input) {
  const raw = input.startsWith("v") ? input.slice(1) : input;
  if (!SEMVER_RE.test(raw)) {
    throw new Error(`版本须为 x.y.z（可选 -prerelease 与 v 前缀）：${input}`);
  }
  return raw;
}

function writeVersions(next) {
  const pkg = readJson(paths.pkg);
  pkg.version = next;
  writeJson(paths.pkg, pkg);

  const lock = readJson(paths.lock);
  lock.version = next;
  if (lock.packages?.[""]) {
    lock.packages[""].version = next;
  }
  writeJson(paths.lock, lock);

  const tauri = readJson(paths.tauri);
  tauri.version = next;
  writeJson(paths.tauri, tauri);

  let cargoText = readFileSync(paths.cargo, "utf8");
  // 仅替换 [package] 段内第一个 version =
  cargoText = cargoText.replace(/^(\[package\][^[]*?^version\s*=\s*")([^"]+)(")/ms, `$1${next}$3`);
  writeFileSync(paths.cargo, cargoText, "utf8");

  // 离线同步 Cargo.lock 中 workspace 自身版本号，不触碰第三方依赖
  execFileSync("cargo", ["update", "--workspace", "--offline", "--manifest-path", paths.cargo], {
    cwd: root,
    stdio: "inherit",
  });
}

function gitStatusPaths() {
  // 关闭 quotepath 避免中文路径被八进制转义；不用 .trim()，保留首行第 1 列状态空格
  const raw = execFileSync("git", ["-c", "core.quotepath=false", "status", "--porcelain"], {
    cwd: root,
    encoding: "utf8",
  }).replace(/(?:\r?\n)+$/, "");
  if (!raw) return [];
  return raw
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) =>
      line
        .slice(3)
        .replace(/\\/g, "/")
        .replace(/^.* -> /, ""),
    );
}

function gitRefCommit(ref) {
  try {
    return execFileSync("git", ["rev-parse", "-q", "--verify", `${ref}^{commit}`], {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    return null;
  }
}

function currentBranch() {
  return execFileSync("git", ["rev-parse", "--abbrev-ref", "HEAD"], {
    cwd: root,
    encoding: "utf8",
  }).trim();
}

/**
 * 改任何文件之前完成所有只读检查，失败零副作用。
 * 返回 { resumePush }：当目标 tag 已指向当前 HEAD 且带 --push 时进入断点续推。
 */
function preflightGit({ current, next, wantPush, allowBranch }) {
  const dirtyPaths = gitStatusPaths();
  const disallowed =
    next === current ? dirtyPaths.filter((p) => !VERSION_FILE_SET.has(p)) : dirtyPaths;
  if (disallowed.length > 0) {
    console.error("工作区有未提交改动，已中止（未修改任何文件）：");
    console.error(disallowed.map((p) => `  ${p}`).join("\n"));
    process.exit(1);
  }

  const branch = currentBranch();
  if (!allowBranch && branch !== "master") {
    console.error(`当前分支为 ${branch}（非 master）。如确需从此分支发版，请加 --allow-branch`);
    process.exit(1);
  }

  const tagName = `v${next}`;
  const tagCommit = gitRefCommit(`refs/tags/${tagName}`);
  const headCommit = gitRefCommit("HEAD");
  if (tagCommit) {
    if (wantPush && next === current && tagCommit === headCommit && dirtyPaths.length === 0) {
      console.log(`检测到 tag ${tagName} 已指向当前 HEAD，进入断点续推模式`);
      return { resumePush: true };
    }
    console.error(`tag ${tagName} 已存在（指向 ${tagCommit.slice(0, 7)}），已中止`);
    process.exit(1);
  }

  return { resumePush: false };
}

function runLocalCi() {
  console.log("推送前执行本地门禁（npm run ci）…");
  execSync("npm run ci", { cwd: root, stdio: "inherit" });
}

function createReleaseCommit(version) {
  execFileSync("git", ["add", ...VERSION_FILES], { cwd: root, stdio: "inherit" });
  const staged = execFileSync("git", ["diff", "--cached", "--name-only"], {
    cwd: root,
    encoding: "utf8",
  }).trim();
  if (staged) {
    execFileSync("git", ["commit", "-m", `chore: release v${version}`], {
      cwd: root,
      stdio: "inherit",
    });
  } else {
    console.log("无版本文件变更，跳过 commit");
  }
}

function createTag(version) {
  execFileSync("git", ["tag", "-a", `v${version}`, "-m", `v${version}`], {
    cwd: root,
    stdio: "inherit",
  });
  console.log(`已创建 tag v${version}`);
}

/** 先推分支：远端 CI 跑在这个提交上，通过了才打 tag。 */
function pushBranch() {
  console.log("\n推送分支 …");
  try {
    execFileSync("git", ["push", "-u", "origin", "HEAD"], { cwd: root, stdio: "inherit" });
  } catch (err) {
    console.error("\n推送分支失败（本地提交已保留，未打 tag）。网络恢复后重跑同一条命令即可。");
    throw err;
  }
}

/** 等远端 CI 给出结论。tag 一推出去就触发 Release，门禁要是在远端才失败，只能删 tag 重打。 */
function ensureRemoteCi(version) {
  const sha = gitRefCommit("HEAD");
  const branch = currentBranch();
  console.log(`\n等待远端 CI（${branch} @ ${sha.slice(0, 7)}）…`);
  // 推送后 GitHub 稍晚才建 run，轮询直到出现
  const findRun = () =>
    execFileSync(
      "gh",
      [
        "run",
        "list",
        "--workflow",
        "ci.yml",
        "--branch",
        branch,
        "--commit",
        sha,
        "--limit",
        "1",
        "--json",
        "databaseId",
        "--jq",
        ".[0].databaseId",
      ],
      { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] },
    ).trim();
  let failure = "远端 CI 未通过。";
  try {
    let runId = "";
    for (let i = 0; i < 24 && !runId; i += 1) {
      runId = findRun();
      if (!runId) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5000);
    }
    if (runId) {
      execFileSync("gh", ["run", "watch", runId, "--exit-status", "--interval", "20"], {
        cwd: root,
        stdio: "inherit",
      });
      return;
    }
    failure = "两分钟内没等到这次推送触发的 CI run。";
  } catch (err) {
    if (err?.code === "ENOENT") {
      failure = "找不到 GitHub CLI（gh），无法确认远端 CI。";
    }
  }
  console.error(failure);
  console.error("tag 没有推送。处理后重跑同一条命令即可：");
  console.error(`  node scripts/bump-version.mjs ${version} --git-tag --push`);
  process.exit(1);
}

function pushRelease(version) {
  const tag = `v${version}`;
  console.log(`\n原子推送分支与 tag ${tag} …`);
  try {
    execFileSync("git", ["push", "--atomic", "-u", "origin", "HEAD", tag], {
      cwd: root,
      stdio: "inherit",
    });
  } catch (err) {
    console.error(`\n推送失败（本地提交与 tag ${tag} 已保留）。网络恢复后可直接续推：`);
    console.error(`  node scripts/bump-version.mjs ${version} --git-tag --push`);
    throw err;
  }
  console.log(`已原子推送 origin HEAD 与 ${tag}（将触发 Release workflow）`);
}

function printUsage() {
  console.log(`用法:
  npm run release:patch|minor|major                # 一键：门禁 + bump + 推分支 + 等远端 CI + tag 推送
  npm run bump -- patch|minor|major|1.2.3-rc.1     # 仅改五处版本号
  node scripts/bump-version.mjs <ver> --git-tag [--push] [--skip-ci] [--allow-branch] [--dry-run]
  npm run bump -- --check                          # 校验五处版本号一致

注意: 勿用 npm run bump -- … --tag（npm 会吞掉 --tag）；请用 --git-tag 或 release:*`);
}

function main() {
  const args = process.argv.slice(2).filter((a) => a !== "--");
  const unknownFlags = args.filter((a) => a.startsWith("-") && !KNOWN_FLAGS.has(a));
  if (unknownFlags.length > 0) {
    console.error(`未知参数：${unknownFlags.join(", ")}`);
    printUsage();
    process.exit(1);
  }

  const check = args.includes(FLAG_CHECK);
  const wantTag = args.includes(FLAG_GIT_TAG) || args.includes(FLAG_TAG_ALIAS);
  const wantPush = args.includes(FLAG_PUSH);
  const skipCi = args.includes(FLAG_SKIP_CI);
  const allowBranch = args.includes(FLAG_ALLOW_BRANCH);
  const dryRun = args.includes(FLAG_DRY_RUN);
  const positional = args.filter((a) => !KNOWN_FLAGS.has(a));

  if (wantPush && !wantTag) {
    console.error("--push 必须与 --git-tag（或 --tag）一起使用");
    printUsage();
    process.exit(1);
  }

  if (check) {
    if (positional.length > 0 || wantTag || wantPush || dryRun) {
      printUsage();
      process.exit(1);
    }
    const v = assertConsistent();
    console.log(`版本一致：${v}`);
    return;
  }

  if (positional.length !== 1) {
    printUsage();
    process.exit(1);
  }

  const current = assertConsistent();
  const spec = positional[0];
  const next =
    spec === "patch" || spec === "minor" || spec === "major"
      ? bumpSemver(current, spec)
      : normalizeVersion(spec);

  if (next === current && !wantTag) {
    console.error(`版本未变化：${current}`);
    process.exit(1);
  }

  let resumePush = false;
  if (wantTag) {
    ({ resumePush } = preflightGit({ current, next, wantPush, allowBranch }));
  }

  if (dryRun) {
    console.log(`[dry-run] 当前 ${current} → 目标 ${next}`);
    if (resumePush) {
      console.log(`[dry-run] 将续推：推送分支、等远端 CI 通过，再原子推送 HEAD 与 v${next}`);
      return;
    }
    if (wantTag && !skipCi) console.log("[dry-run] 将执行本地门禁：npm run ci");
    if (next !== current) {
      console.log(`[dry-run] 将写入五处版本号并同步 Cargo.lock：${current} → ${next}`);
    }
    if (wantTag) console.log("[dry-run] 将提交（有版本变更时）");
    if (wantPush) {
      console.log(`[dry-run] 将先推送分支、等远端 CI 通过，再创建 tag v${next} 并原子推送`);
    } else if (wantTag) {
      console.log(`[dry-run] 将创建 tag v${next}（不推送，不查远端 CI）`);
    }
    return;
  }

  if (resumePush) {
    pushBranch();
    ensureRemoteCi(next);
    pushRelease(next);
    return;
  }

  if (wantTag && !skipCi) {
    runLocalCi();
  }

  if (next !== current) {
    writeVersions(next);
    assertConsistent();
    console.log(`${current} → ${next}`);
  } else {
    console.log(`版本已是 ${next}，仅执行 --git-tag`);
  }

  if (wantTag) {
    createReleaseCommit(next);
    if (wantPush) {
      pushBranch();
      ensureRemoteCi(next);
      createTag(next);
      pushRelease(next);
    } else {
      createTag(next);
      console.log("未加 --push。需要推送时（会先等远端 CI 通过）：");
      console.log(`  node scripts/bump-version.mjs ${next} --git-tag --push`);
    }
  } else {
    console.log("已写入五处 version。继续发版：");
    console.log(`  node scripts/bump-version.mjs ${next} --git-tag --push`);
  }
}

main();
