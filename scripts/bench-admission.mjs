import { execFile, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { cpus, release, totalmem } from "node:os";
import { dirname, resolve } from "node:path";
import { setTimeout } from "node:timers/promises";
import { promisify } from "node:util";

const run = promisify(execFile);
const args = process.argv.slice(2);
const capacity = args.includes("--capacity");
const output = resolve(
  args.find((arg) => arg !== "--capacity") ??
    (capacity
      ? "test-results/audit-capacity.json"
      : "test-results/admission.json"),
);
if (capacity && !process.env.CHESS2GM_ENGINE_PATH) {
  process.stderr.write("--capacity requires CHESS2GM_ENGINE_PATH\n");
  process.exit(1);
}
const password = randomBytes(24).toString("hex");
const container = `chess2gm-admission-${randomBytes(6).toString("hex")}`;
const database = "chess2gm_admission";
const abort = new AbortController();
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.once(signal, () => abort.abort());
}

let started = false;
try {
  await run(
    "docker",
    [
      "run",
      "--rm",
      "-d",
      "--name",
      container,
      "--tmpfs",
      "/var/lib/postgresql:rw",
      "--memory",
      "768m",
      "-e",
      "POSTGRES_PASSWORD",
      "-e",
      `POSTGRES_DB=${database}`,
      "-p",
      "127.0.0.1::5432",
      "postgres:18.6",
      "-c",
      "shared_preload_libraries=pg_stat_statements",
      "-c",
      "pg_stat_statements.track=all",
    ],
    { env: { ...process.env, POSTGRES_PASSWORD: password } },
  );
  started = true;

  for (let attempt = 0; ; attempt += 1) {
    try {
      await run(
        "docker",
        [
          "exec",
          container,
          "pg_isready",
          "-h",
          "127.0.0.1",
          "-U",
          "postgres",
          "-d",
          database,
        ],
        {
          signal: abort.signal,
        },
      );
      break;
    } catch (error) {
      if (attempt === 199 || abort.signal.aborted) throw error;
      await setTimeout(100, undefined, { signal: abort.signal });
    }
  }

  const { stdout: mapping } = await run("docker", [
    "port",
    container,
    "5432/tcp",
  ]);
  const port = mapping.trim().split(":").at(-1);
  if (!/^\d+$/.test(port)) throw new Error("Expected a local PostgreSQL port");
  const { stdout: image } = await run("docker", [
    "image",
    "inspect",
    "postgres:18.6",
    "--format",
    "{{index .RepoDigests 0}}",
  ]);
  const { stdout, stderr } = await run(
    "cargo",
    [
      "run",
      "--locked",
      "-p",
      "chess2gm-api",
      "--example",
      capacity ? "bench-audit-capacity" : "bench-admission",
    ],
    {
      env: {
        ...process.env,
        CHESS2GM_ADMISSION_DATABASE_URL: `postgresql://postgres:${password}@127.0.0.1:${port}/${database}`,
      },
      maxBuffer: 4 * 1024 * 1024,
      signal: abort.signal,
    },
  );
  process.stderr.write(stderr.replaceAll(password, "<redacted>"));
  const result = {
    measuredAt: new Date().toISOString(),
    sourceRevision: (await run("git", ["rev-parse", "HEAD"])).stdout.trim(),
    toolchain: {
      node: process.version,
      rust: (await run("rustc", ["--version"])).stdout.trim(),
    },
    host: {
      platform: process.platform,
      kernel: release(),
      architecture: process.arch,
      cpu: cpus()[0].model,
      logicalCpus: cpus().length,
      memoryGiB: Math.round(totalmem() / 1024 ** 3),
    },
    postgresImage: image.trim(),
    ...(capacity
      ? {
          clockTicksPerSecond: Number(
            (await run("getconf", ["CLK_TCK"])).stdout.trim(),
          ),
        }
      : {}),
    ...JSON.parse(stdout),
  };
  await mkdir(dirname(output), { recursive: true });
  await writeFile(output, `${JSON.stringify(result, null, 2)}\n`);
  process.stdout.write(
    `Recorded ${capacity ? "audit capacity" : "admission"} measurements in ${output}\n`,
  );
} catch (error) {
  process.stderr.write(
    `${String(error.stderr ?? error.message).replaceAll(password, "<redacted>")}\n`,
  );
  process.exitCode = 1;
} finally {
  if (
    started &&
    spawnSync("docker", ["rm", "-f", container], { stdio: "ignore" }).status !==
      0
  ) {
    process.stderr.write(
      "Could not remove the disposable benchmark database\n",
    );
    process.exitCode = 1;
  }
}
