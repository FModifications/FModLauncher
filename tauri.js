import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const directory = fileURLToPath(new URL(".", import.meta.url));
const cliPath = fileURLToPath(new URL("node_modules/@tauri-apps/cli/tauri.js", import.meta.url));
const args = process.argv.slice(2);
const commandIndex = args.findIndex((arg) => arg !== "--verbose" && !/^-v+$/.test(arg));
const command = args[commandIndex];
const separator = args.indexOf("--");
const options = args.slice(commandIndex + 1, separator === -1 ? undefined : separator);
const runnerArgs = separator === -1 ? [] : args.slice(separator + 1);
const applicationArgs = runnerArgs.indexOf("--");
const cargoArgs = runnerArgs.slice(0, applicationArgs === -1 ? undefined : applicationArgs);
const debugBuild = options.some((arg) => arg === "--debug" || /^-[vd]*d[vd]*$/.test(arg));
const releaseProfile = cargoArgs.some((arg, index) => {
  if (arg === "--profile") {
    return cargoArgs[index + 1] !== "dev";
  }

  if (arg.startsWith("--profile=")) {
    return arg !== "--profile=dev";
  }

  return arg === "--release" || /^-[vqk]*r/.test(arg);
});
const development = !releaseProfile && ((command === "dev" && !options.includes("--release")) || (command === "build" && debugBuild));

function runCli(args, env = process.env) {
  const nodeOptions = development && existsSync(join(directory, ".env")) ? ["--env-file=.env"] : [];
  const result = spawnSync(process.execPath, [...nodeOptions, cliPath, ...args], { cwd: directory, stdio: "inherit", env });

  if (result.error) {
    throw result.error;
  }

  return result.status ?? 1;
}

function buildRelease() {
  const native = join(directory, "src-tauri");
  const target = join(native, "target");
  mkdirSync(target, { recursive: true });
  const scratch = mkdtempSync(join(target, "frontend-"));
  const assets = join(scratch, "assets");

  try {
    // Tauri embeds every file under frontendDist, including local editor and Finder metadata.
    cpSync(join(directory, "src"), assets, { recursive: true, filter: (path) => !basename(path).startsWith(".") });
    const config = JSON.stringify({ build: { frontendDist: relative(native, assets) } });
    const cliArgs = [...args.slice(0, commandIndex + 1), "--config", config, ...options, "--", ...runnerArgs];
    const cargoHome = resolve(native, process.env.CARGO_HOME || join(homedir(), ".cargo"));
    const flags = [`--remap-path-prefix=${cargoHome}=cargo`, `--remap-path-prefix=${native}=launcher`];
    const flagCheck = join(scratch, "target-flags");
    const env = { ...process.env, FMOD_RELEASE_FLAG_CHECK: flagCheck, FMOD_RELEASE_REMAPS: flags.join("\x1f") };
    if (env.CARGO_ENCODED_RUSTFLAGS !== undefined) {
      env.CARGO_ENCODED_RUSTFLAGS = [env.CARGO_ENCODED_RUSTFLAGS, ...flags].filter(Boolean).join("\x1f");
    } else if (env.RUSTFLAGS !== undefined) {
      if (flags.some((flag) => flag.includes(" "))) {
        const existing = env.RUSTFLAGS.split(" ").filter(Boolean);
        env.CARGO_ENCODED_RUSTFLAGS = [...existing, ...flags].join("\x1f");
      } else {
        env.RUSTFLAGS = [env.RUSTFLAGS, ...flags].join(" ");
      }
    } else {
      const simpleFlags = flags.filter((flag) => !flag.includes(" "));
      env.CARGO_BUILD_RUSTFLAGS = [env.CARGO_BUILD_RUSTFLAGS, "--cfg=fmod_release_build_flags", ...simpleFlags].filter(Boolean).join(" ");
    }

    const retried = new Set();
    while (true) {
      const status = runCli(cliArgs, env);
      if (status === 0 || !existsSync(flagCheck)) {
        return status;
      }

      // Cargo ignores build.rustflags when the runner or a target supplies its own flags.
      const [target, ...inherited] = readFileSync(flagCheck, "utf8").split("\x1f");
      rmSync(flagCheck);
      if (retried.has(target)) {
        return status;
      }

      retried.add(target);
      const settings = JSON.stringify([...inherited, ...flags]);
      cliArgs.push("--config", `target.'${target}'.rustflags=${settings}`);
    }
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

if (command === "build" && debugBuild && releaseProfile) {
  // Tauri would bundle from the debug directory even if Cargo writes the executable elsewhere.
  console.error("A debug bundle must use the Cargo dev profile. For a release bundle, run tauri build without --debug.");
  process.exitCode = 1;
} else {
  process.exitCode = command === "build" && !debugBuild ? buildRelease() : runCli(args);
}
