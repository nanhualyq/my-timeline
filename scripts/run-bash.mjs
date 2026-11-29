// Run a bash script from an npm script, with the *Git* bash on Windows.
//
// npm executes scripts through cmd.exe on Windows, where `bash` resolves through
// PATH. `C:\Windows\System32\bash.exe` is the WSL launcher, and it wins whenever
// System32 precedes Git's bin directory — the script then runs as Linux bash,
// which has no `LOCALAPPDATA`, no `cygpath` and none of the Windows paths these
// scripts drive (`scripts/android-dev.sh`, `scripts/emulator.sh`). Resolving Git
// Bash explicitly here makes the npm entry point behave the same from Git Bash,
// PowerShell, VS Code and a plain cmd window.
//
//   node scripts/run-bash.mjs scripts/emulator.sh --fix
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { delimiter, join, resolve } from "node:path";

const [script, ...args] = process.argv.slice(2);
if (!script) {
  console.error("usage: node scripts/run-bash.mjs <script.sh> [args…]");
  process.exit(2);
}

const isWslLauncher = (path) => /[\\/]Windows[\\/]System32[\\/]bash\.exe$/i.test(path);

function findGitBash() {
  const fromEnv = process.env.GIT_BASH;
  if (fromEnv && existsSync(fromEnv)) return fromEnv;

  const candidates = [
    process.env.ProgramFiles && join(process.env.ProgramFiles, "Git", "bin", "bash.exe"),
    process.env.ProgramW6432 && join(process.env.ProgramW6432, "Git", "bin", "bash.exe"),
    process.env.LOCALAPPDATA && join(process.env.LOCALAPPDATA, "Programs", "Git", "bin", "bash.exe"),
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (existsSync(candidate) && !isWslLauncher(candidate)) return candidate;
  }

  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (!dir) continue;
    const candidate = join(dir, "bash.exe");
    if (existsSync(candidate) && !isWslLauncher(candidate)) return candidate;
  }
  return undefined;
}

const bash = findGitBash();
if (!bash) {
  console.error(
    "no Git Bash found. Install Git for Windows, or set GIT_BASH to the full path of its bash.exe.",
  );
  process.exit(1);
}

// Forward slashes so MSYS `cd`/`dirname`/`cygpath` inside the script see a path it
// understands, whatever cwd this was started from.
const target = resolve(script).split("\\").join("/");
if (process.env.RUN_BASH_VERBOSE) console.error(`run-bash: ${bash} ${target}`);

const child = spawn(bash, [target, ...args], { stdio: "inherit" });
child.on("error", (err) => {
  console.error(`run-bash: cannot start ${bash}: ${err.message}`);
  process.exit(1);
});
child.on("exit", (code) => process.exit(code ?? 1));
