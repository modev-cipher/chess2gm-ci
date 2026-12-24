"""Run only against a disposable review-owned PostgreSQL; never use a user's DB URL."""
import argparse
import os
import pathlib
import secrets
import subprocess
import time
import uuid

root = pathlib.Path(__file__).resolve().parent.parent
arguments = argparse.ArgumentParser(description=__doc__)
arguments.add_argument("--evidence-dir", type=pathlib.Path, default=root / "test-results/core-postgres")
arguments.add_argument("--with-engine", action="store_true", help="Run the opt-in Stockfish/PostgreSQL integration tests")
arguments.add_argument("--verify-roles", action="store_true", help="Run only the PostgreSQL service-role isolation integration tests")
options = arguments.parse_args()
if options.with_engine and options.verify_roles:
    arguments.error("--with-engine and --verify-roles cannot be combined")
if options.with_engine and not os.environ.get("CHESS2GM_ENGINE_PATH"):
    arguments.error("--with-engine requires CHESS2GM_ENGINE_PATH")
name = "chess2gm-test-" + uuid.uuid4().hex[:12]
password = secrets.token_urlsafe(32)
environment = os.environ.copy()
environment["POSTGRES_PASSWORD"] = password
started = False
try:
    subprocess.run(["docker", "run", "--rm", "-d", "--name", name,
                    "--tmpfs", "/var/lib/postgresql:rw", "--memory", "768m",
                    "-e", "POSTGRES_PASSWORD", "-e", "POSTGRES_DB=chess2gm_test",
                    "-p", "127.0.0.1::5432", "postgres:18.6"],
                   check=True, env=environment, stdout=subprocess.DEVNULL)
    started = True
    for _ in range(200):
        ready = subprocess.run(["docker", "exec", name, "pg_isready", "-h", "127.0.0.1",
                                "-U", "postgres", "-d", "chess2gm_test"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if ready.returncode == 0:
            break
        time.sleep(0.1)
    else:
        raise RuntimeError("Disposable PostgreSQL did not become ready")
    port = subprocess.check_output(["docker", "port", name, "5432/tcp"], text=True).strip().rsplit(":", 1)[1]
    environment["DATABASE_URL"] = f"postgresql://postgres:{password}@127.0.0.1:{port}/chess2gm_test"
    version = subprocess.check_output(["docker", "exec", name, "psql", "-U", "postgres", "-Atc", "SHOW server_version"], text=True).strip()
    if not version.startswith("18.6 "):
        raise RuntimeError("Expected PostgreSQL 18.6")
    test_target = ["--test", "roles"] if options.verify_roles else ["--tests"]
    selector = [] if options.verify_roles else (["real_stockfish_postgres_"] if options.with_engine else ["--skip", "real_stockfish_"])
    result = subprocess.run(
        ["cargo", "test", "--locked", "-p", "chess2gm-api", *test_target, "--",
         "--ignored", "--test-threads=1", *selector],
        cwd=root, env=environment, capture_output=True, text=True,
    )
    log = (result.stdout + result.stderr).replace(password, "<redacted>")
    print(log)
    options.evidence_dir.mkdir(parents=True, exist_ok=True)
    artifact = (
        "postgres-roles-test.log"
        if options.verify_roles
        else ("postgres-engine-test.log" if options.with_engine else "postgres-test.log")
    )
    output = options.evidence_dir / artifact
    output.write_text(log)
    if result.returncode:
        raise SystemExit(result.returncode)
finally:
    if started:
        subprocess.run(["docker", "rm", "-f", name], check=True, stdout=subprocess.DEVNULL)
        print("Removed the disposable test database.")
