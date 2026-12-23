"""Run live Web<->API Playwright smoke E2E against a disposable PostgreSQL 18.6 container."""
from __future__ import annotations

import argparse
import os
import pathlib
import secrets
import signal
import subprocess
import time
import urllib.request
import uuid

root = pathlib.Path(__file__).resolve().parent.parent
arguments = argparse.ArgumentParser(description=__doc__)
arguments.add_argument(
    "--with-engine",
    action="store_true",
    help="Run live E2E against the verified Stockfish engine named by CHESS2GM_ENGINE_PATH",
)
options = arguments.parse_args()

env = os.environ.copy()
if options.with_engine:
    engine_path = env.get("CHESS2GM_ENGINE_PATH", "").strip()
    if not engine_path:
        arguments.error("--with-engine requires CHESS2GM_ENGINE_PATH")
    if not pathlib.Path(engine_path).is_file():
        arguments.error(f"CHESS2GM_ENGINE_PATH does not exist: {engine_path}")
    env["CHESS2GM_ENGINE_PATH"] = engine_path
    env["CHESS2GM_E2E_USE_REAL_ENGINE"] = "1"
    if not env.get("CHESS2GM_ENGINE_PROCESSES", "").strip():
        env["CHESS2GM_ENGINE_PROCESSES"] = "2"
else:
    env.pop("CHESS2GM_E2E_USE_REAL_ENGINE", None)
    env.pop("CHESS2GM_ENGINE_PATH", None)

name = "chess2gm-e2e-" + uuid.uuid4().hex[:12]
password = secrets.token_urlsafe(32)
env["POSTGRES_PASSWORD"] = password

docker_started = False
api_proc = None
vite_proc = None


def wait_http(url: str, timeout_sec: float, proc: subprocess.Popen | None = None) -> None:
    deadline = time.monotonic() + timeout_sec
    last_err = None
    while time.monotonic() < deadline:
        if proc is not None and proc.poll() is not None:
            raise RuntimeError(f"Process exited early with code {proc.returncode} while waiting for {url}")
        try:
            with urllib.request.urlopen(url, timeout=1.5) as resp:
                if 200 <= resp.status < 300:
                    return
        except Exception as exc:
            last_err = exc
        time.sleep(0.25)
    raise RuntimeError(f"Timed out waiting for {url} ({last_err})")


def stop_proc(proc: subprocess.Popen | None) -> None:
    if proc is None or proc.poll() is not None:
        return
    try:
        proc.send_signal(signal.SIGTERM)
        proc.wait(timeout=8)
    except Exception:
        try:
            proc.kill()
            proc.wait(timeout=3)
        except Exception:
            pass


try:
    for cmd in (
        ["npm", "run", "generate:contracts"],
        ["npm", "run", "build:wasm"],
        ["cargo", "build", "--locked", "-p", "chess2gm-api", "--example", "live-e2e-server"],
    ):
        subprocess.run(cmd, cwd=root, check=True, env=env)

    subprocess.run(
        [
            "docker", "run", "--rm", "-d", "--name", name,
            "--tmpfs", "/var/lib/postgresql:rw", "--memory", "768m",
            "-e", "POSTGRES_PASSWORD", "-e", "POSTGRES_DB=chess2gm_e2e",
            "-p", "127.0.0.1::5432", "postgres:18.6",
        ],
        check=True,
        env=env,
        stdout=subprocess.DEVNULL,
    )
    docker_started = True

    for _ in range(200):
        ready = subprocess.run(
            ["docker", "exec", name, "pg_isready", "-h", "127.0.0.1", "-U", "postgres", "-d", "chess2gm_e2e"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        if ready.returncode == 0:
            break
        time.sleep(0.1)
    else:
        raise RuntimeError("Disposable PostgreSQL did not become ready")

    pg_port = subprocess.check_output(["docker", "port", name, "5432/tcp"], text=True).strip().rsplit(":", 1)[1]
    env["DATABASE_URL"] = f"postgresql://postgres:{password}@127.0.0.1:{pg_port}/chess2gm_e2e"
    env["CHESS2GM_BIND"] = "127.0.0.1:3001"
    env["CHESS2GM_ALLOWED_ORIGINS"] = "http://127.0.0.1:5173"

    server_bin = root / "target" / "debug" / "examples" / ("live-e2e-server.exe" if os.name == "nt" else "live-e2e-server")
    api_proc = subprocess.Popen([str(server_bin)], cwd=root, env=env)
    wait_http("http://127.0.0.1:3001/api/health/ready", 30.0, proc=api_proc)

    vite_proc = subprocess.Popen(
        [
            "node",
            "node_modules/vite/bin/vite.js",
            "apps/web",
            "--config",
            "apps/web/vite.config.ts",
        ],
        cwd=root,
        env=env,
    )
    wait_http("http://127.0.0.1:5173/", 30.0, proc=vite_proc)

    result = subprocess.run(
        ["npx", "playwright", "test", "--config", "playwright.live.config.mjs"],
        cwd=root,
        env=env,
    )
    if result.returncode != 0:
        raise SystemExit(result.returncode)
finally:
    stop_proc(vite_proc)
    stop_proc(api_proc)
    if docker_started:
        subprocess.run(["docker", "rm", "-f", name], check=False, stdout=subprocess.DEVNULL)
        print("Removed disposable E2E database.")
