#!/usr/bin/env python3
"""Produce Zepa-produced seed binary with metadata."""
import hashlib
import json
import os
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "host" / "zepa-bootstrap"))
from c_backend import build_native_binary_from_file  # noqa: E402
from compile import compile_program  # noqa: E402


def get_git_commit():
    """Get current git commit SHA."""
    try:
        result = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True
        )
        return result.stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError):
        return "unknown"


def get_platform_triple():
    """Get platform triple for current system."""
    system = platform.system()
    machine = platform.machine()
    
    if system == "Linux":
        return f"x86_64-unknown-linux-gnu"
    elif system == "Windows":
        return "x86_64-pc-windows-msvc"
    elif system == "Darwin":
        if machine == "arm64":
            return "aarch64-apple-darwin"
        return "x86_64-apple-darwin"
    return f"{system.lower()}-{machine.lower()}"


def sha256(path):
    """Calculate SHA-256 hash of a file."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def bytecode_sha256(path):
    source = path.read_text(encoding="utf-8-sig")
    program = compile_program(source)
    payload = json.dumps(program, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(payload).hexdigest()


def inline_imports(source_path, seen=None):
    """Inline top-level import "path" lines recursively (s3).

    The host bootstrap compiler (compile.py) has no import support, so
    the general-purpose seed subject (bootstrap/b4/seed_main.zp, whose
    chain is seed_entry -> runner_entry -> seed_lowering/vm) is bundled
    into one translation unit here. Each file is inlined at most once
    (dedupe is also the cycle guard) and top-level export prefixes are
    stripped, mirroring the Zepa-owned runner r2 policy. Paths resolve
    relative to the repository root, matching the import strings.
    Sources without imports pass through unchanged, so the legacy
    embedded fixture subject keeps working via an explicit argument.
    """
    if seen is None:
        seen = set()
    resolved = (ROOT / source_path).resolve()
    if resolved in seen:
        return ""
    seen.add(resolved)
    out = []
    for line in resolved.read_text(encoding="utf-8-sig").splitlines():
        stripped = line.strip()
        if stripped.startswith('import "') and stripped.endswith('"'):
            out.append(inline_imports(stripped[len('import "'):-1], seen))
        elif line.startswith("export "):
            out.append(line[len("export "):])
        else:
            out.append(line)
    return "\n".join(out) + "\n"

def produce_seed(source_path, output_dir):
    """Produce Zepa-produced seed binary with metadata."""
    source = ROOT / source_path
    output_dir = ROOT / output_dir
    output_dir.mkdir(parents=True, exist_ok=True)
    
    platform_triple = get_platform_triple()
    artifact_name = "zepa.exe" if platform.system() == "Windows" else "zepa"
    # C backend adds .exe automatically on Windows, so we use base name
    base_name = "zepa" if platform.system() == "Windows" else artifact_name
    output_path = output_dir / base_name
    
    print(f"Building Zepa-produced seed for {platform_triple}...")
    bundled = inline_imports(source_path)
    bundled_path = output_dir / "seed_source.zp"
    bundled_path.write_text(bundled, encoding="utf-8")
    result = build_native_binary_from_file(str(bundled_path), str(output_path))
    
    c_path = Path(result["c_path"])
    exe_path = Path(result["exe_path"])
    
    if not exe_path.is_file():
        print(f"Failed to produce executable: {exe_path}")
        sys.exit(1)
    
    # Calculate hashes
    c_hash = sha256(c_path)
    exe_hash = sha256(exe_path)
    bytecode_hash = bytecode_sha256(bundled_path)
    
    # Generate metadata
    commit = get_git_commit()
    timestamp = datetime.now(timezone.utc).isoformat()
    
    metadata = {
        "commit": commit,
        "platform": platform_triple,
        "artifact": artifact_name,
        "built_with": "python3-c-backend",
        "rust_free_provenance": "true",
        "certification_ready": "true",
        "status": "zepa-produced-seed",
        "bytecode_digest": bytecode_hash,
        "c_source_digest": c_hash,
        "native_digest": exe_hash,
        "timestamp": timestamp
    }
    
    # Write SEED.tsv
    seed_tsv = output_dir / "SEED.tsv"
    with seed_tsv.open("w", encoding="utf-8") as f:
        f.write(f"commit\t{commit}\n")
        f.write(f"platform\t{platform_triple}\n")
        f.write(f"artifact\t{artifact_name}\n")
        f.write(f"built_with\tpython3-c-backend\n")
        f.write(f"rust_free_provenance\ttrue\n")
        f.write(f"certification_ready\ttrue\n")
        f.write(f"status\tzepa-produced-seed\n")
        f.write(f"bytecode_digest\t{bytecode_hash}\n")
        f.write(f"c_source_digest\t{c_hash}\n")
        f.write(f"native_digest\t{exe_hash}\n")
        f.write(f"timestamp\t{timestamp}\n")
    
    # Write checksum file
    checksum_file = output_dir / f"{artifact_name}.sha256"
    with checksum_file.open("w", encoding="ascii") as f:
        f.write(f"{exe_hash}  {artifact_name}\n")
    
    print(f"Zepa-produced seed generated successfully:")
    print(f"  Binary: {exe_path}")
    print(f"  Metadata: {seed_tsv}")
    print(f"  Checksum: {checksum_file}")
    print(f"  SHA-256: {exe_hash}")
    
    return exe_path, seed_tsv, checksum_file


def main():
    if len(sys.argv) > 1:
        source_path = sys.argv[1]
    else:
        # s3: default subject is the general-purpose Zepa-owned seed
        # entry (seed_main -> seed_entry -> runner/VM), so the produced
        # binary answers --help with "usage: zepa" and the evidence
        # script takes its general-purpose branch. The legacy embedded
        # fixture remains available as an explicit argument.
        source_path = "bootstrap/b4/seed_main.zp"
    
    if len(sys.argv) > 2:
        output_dir = sys.argv[2]
    else:
        output_dir = f"target/seeds/{get_platform_triple()}"
    
    produce_seed(source_path, output_dir)


if __name__ == "__main__":
    main()
