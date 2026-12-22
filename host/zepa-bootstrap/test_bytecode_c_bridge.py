#!/usr/bin/env python3
"""Focused parity tests for the canonical bytecode to C bridge."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "host" / "zepa-bootstrap"))

import c_backend  # noqa: E402
from c_backend import (  # noqa: E402
    BytecodeValidationError,
    build_native_binary_from_bytecode,
    compile_c,
    emit_c,
    emit_c_from_bytecode,
    find_c_compiler,
    validate_canonical_bytecode,
)
from compile import compile_program  # noqa: E402


_PROGRAMS = (
    ("arithmetic", "let x = 2 + 3\nsay x\n", ["5"]),
    ("branch", "let x = 4\nif x > 2:\n    say x\nelse:\n    say 0\n", ["4"]),
    ("function", "fn add(a, b):\n    return a + b\nsay add(2, 8)\n", ["10"]),
    ("loop", "let values = [1, 2, 3]\nlet total = 0\nfor value in values:\n    total = total + value\nsay total\n", ["6"]),
    ("map", "let values = {}\nvalues[\"answer\"] = 42\nsay values[\"answer\"]\n", ["42"]),
)


def _canonical(program):
    return {
        "kind": "zepa.bytecode",
        "schema_version": 1,
        "instructions": program,
    }


class BytecodeCBridgeTest(unittest.TestCase):
    def test_msvc_reproducible_build_uses_stable_object_filename(self):
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-msvc-") as tmp:
            c_path = Path(tmp) / "input.c"
            out_path = Path(tmp) / "output"
            c_path.write_text("int main(void) { return 0; }\n", encoding="utf-8")
            batch_contents = []

            def run_compiler(args, **kwargs):
                batch_contents.append(Path(args[-1]).read_text(encoding="utf-8"))
                Path(f"{out_path}.exe").write_bytes(b"MZ")
                return subprocess.CompletedProcess(
                    args=args, returncode=0, stdout="", stderr="")

            with (
                patch("c_backend._find_vcvars", return_value=None),
                patch("c_backend.platform.system", return_value="Windows"),
                patch("c_backend._normalize_windows_pe") as normalize_pe,
                patch("c_backend.subprocess.run", side_effect=run_compiler),
                patch("c_backend.shutil.which", return_value=None),
            ):
                compile_c(str(c_path), str(out_path), compiler="cl.exe")

            self.assertEqual(len(batch_contents), 1)
            self.assertIn(f'/Fo:"{out_path}.zepa-backend.obj"', batch_contents[0])
            self.assertFalse(Path(f"{out_path}.zepa-backend.obj").exists())
            normalize_pe.assert_called_once_with(f"{out_path}.exe")

    def test_windows_pe_normalization_removes_timestamp_nondeterminism(self):
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-pe-") as tmp:
            first_path = Path(tmp) / "first.exe"
            second_path = Path(tmp) / "second.exe"
            pe_offset = 0x80
            coff_offset = pe_offset + 4
            optional_offset = coff_offset + 20

            def write_pe(path, timestamp, checksum):
                image = bytearray(512)
                image[:2] = b"MZ"
                image[0x3C:0x40] = pe_offset.to_bytes(4, "little")
                image[pe_offset:pe_offset + 4] = b"PE\0\0"
                image[coff_offset + 16:coff_offset + 18] = (0xF0).to_bytes(2, "little")
                image[coff_offset + 4:coff_offset + 8] = timestamp.to_bytes(4, "little")
                image[optional_offset:optional_offset + 2] = (0x20B).to_bytes(2, "little")
                checksum_offset = optional_offset + 64
                image[checksum_offset:checksum_offset + 4] = checksum.to_bytes(4, "little")
                path.write_bytes(image)

            write_pe(first_path, 1_800_000_000, 123)
            write_pe(second_path, 1_800_000_001, 456)
            c_backend._normalize_windows_pe(first_path)
            c_backend._normalize_windows_pe(second_path)

            self.assertEqual(first_path.read_bytes(), second_path.read_bytes())
            normalized = first_path.read_bytes()
            self.assertEqual(
                int.from_bytes(normalized[coff_offset + 4:coff_offset + 8], "little"),
                0,
            )
            self.assertNotEqual(
                int.from_bytes(
                    normalized[optional_offset + 64:optional_offset + 68], "little"),
                0,
            )

    def test_macos_preserves_linker_uuid_and_skips_elf_stripping(self):
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-macos-") as tmp:
            c_path = Path(tmp) / "input.c"
            out_path = Path(tmp) / "output"
            c_path.write_text("int main(void) { return 0; }\n", encoding="utf-8")
            with (
                patch("c_backend.platform.system", return_value="Darwin"),
                patch("c_backend.subprocess.run") as run_compiler,
                patch("c_backend.shutil.which", return_value="strip"),
            ):
                run_compiler.return_value = subprocess.CompletedProcess(
                    args=["clang"], returncode=0, stdout="", stderr="")
                compile_c(str(c_path), str(out_path), compiler="clang")

            command = run_compiler.call_args.args[0]
            self.assertNotIn("-Wl,-no_uuid", command)
            self.assertEqual(run_compiler.call_count, 1)

    def test_emit_c_matches_reference_for_compile_programs(self):
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-") as tmp:
            tmpdir = Path(tmp)
            for name, source, expected in _PROGRAMS:
                with self.subTest(program=name):
                    program = compile_program(source)
                    reference_path = tmpdir / (name + "-reference.c")
                    bridge_path = tmpdir / (name + "-bridge.c")
                    emit_c(program, str(reference_path))
                    emit_c_from_bytecode(_canonical(program), str(bridge_path))
                    self.assertEqual(reference_path.read_bytes(), bridge_path.read_bytes())

    def test_native_artifacts_match_reference_when_compiler_exists(self):
        compiler = find_c_compiler()
        if compiler is None:
            self.skipTest("no system C compiler is available")

        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-native-") as tmp:
            tmpdir = Path(tmp)
            for name, source, expected in _PROGRAMS:
                with self.subTest(program=name):
                    program = compile_program(source)
                    reference_c = tmpdir / (name + "-reference.c")
                    reference_exe = tmpdir / (name + "-reference")
                    emit_c(program, str(reference_c))
                    compile_c(str(reference_c), str(reference_exe), compiler=compiler)

                    bridge = build_native_binary_from_bytecode(
                        _canonical(program), str(tmpdir / (name + "-bridge")),
                        compiler=compiler)
                    bridge_exe = Path(bridge["exe_path"])
                    self.assertTrue(bridge_exe.is_file())

                    reference_run = subprocess.run(
                        [str(reference_exe)], capture_output=True, text=True)
                    bridge_run = subprocess.run(
                        [str(bridge_exe)], capture_output=True, text=True)
                    self.assertEqual(reference_run.returncode, bridge_run.returncode)
                    self.assertEqual(reference_run.stdout, bridge_run.stdout)
                    self.assertEqual(reference_run.stderr, bridge_run.stderr)
                    self.assertEqual(
                        [line for line in bridge_run.stdout.splitlines() if line],
                        expected)

    def test_b3_dup_and_index_instructions_emit_native_artifacts(self):
        compiler = find_c_compiler()
        if compiler is None:
            self.skipTest("no system C compiler is available")

        program = [
            {"op": "const", "value": 1},
            {"op": "const", "value": 2},
            {"op": "make_list", "count": 2},
            {"op": "const", "value": 0},
            {"op": "index"},
            {"op": "const", "value": 1},
            {"op": "dup"},
            {"op": "add"},
            {"op": "print"},
            {"op": "halt"},
        ]
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-b3-") as tmp:
            result = build_native_binary_from_bytecode(
                _canonical(program), str(Path(tmp) / "b3"), compiler=compiler)
            run = subprocess.run(
                [result["exe_path"]], capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertEqual(run.stdout.splitlines(), ["2"])

    def test_rejects_noncanonical_and_unsupported_bytecode(self):
        cases = (
            [{"op": "const", "value": 1}],
            {"kind": "zepa.bytecode", "schema_version": 2, "instructions": []},
            {"kind": "zepa.bytecode", "schema_version": 1,
             "instructions": [{"op": "raise"}]},
            {"artifact_kind": "bytecode", "instructions": "not-a-list"},
        )
        for artifact in cases:
            with self.subTest(artifact=artifact):
                with self.assertRaises(BytecodeValidationError):
                    validate_canonical_bytecode(artifact)

    def test_accepts_driver_bytecode_artifact(self):
        artifact = {
            "artifact_kind": "bytecode",
            "instructions": [
                {"op": "const", "value": "driver"},
                {"op": "print"},
                {"op": "halt"},
            ],
        }
        with tempfile.TemporaryDirectory(prefix="zepa-bytecode-c-driver-") as tmp:
            output = Path(tmp) / "driver.c"
            emit_c_from_bytecode(artifact, str(output))
            self.assertIn("driver", output.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
