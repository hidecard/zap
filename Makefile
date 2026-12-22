.PHONY: native native-run native-test host-test legacy-test legacy-parity legacy-parity-inventory bootstrap-b1-arbitrary-test bootstrap-b1-full-corpus-test bootstrap-b1-parser-corpus-test bootstrap-non-rust-test bootstrap-driver-contract-test bootstrap-driver-module-test bootstrap-module-ownership-test bootstrap-frontend-ownership-test bootstrap-backend-ownership-test bootstrap-byte-determinism-test bootstrap-second-stage-test bootstrap-three-stage-test bootstrap-clean-env-test bootstrap-self-rebuild-test bootstrap-b4-c-backend-test bootstrap-b4-c-backend-structure-test bootstrap-b4-c-backend-result-contract-test bootstrap-b4-c-backend-validation-parity-test bootstrap-b3-bytecode-c-bridge-test test package clean

native:
	cargo build --release --locked --manifest-path native/Cargo.toml
	mkdir -p bin
	cp native/target/release/zepa bin/zepa
	chmod 0755 bin/zepa
	bin/zepa --version

native-run: native
	./bin/zepa examples/native_hello.zp

native-test:
	cargo test --manifest-path native/Cargo.toml --all-targets --all-features --locked

host-test:
	cargo test --manifest-path host/zepa-host/Cargo.toml --all-targets --locked

doctor:
	bash scripts/doctor.sh

bootstrap-test:
	./scripts/bootstrap/verify_b0_artifacts.sh --release

bootstrap-b1-test:
	./scripts/bootstrap/verify_b1_lexer.sh

bootstrap-b1-arbitrary-test:
	./scripts/bootstrap/verify_b1_arbitrary_blocks.sh

bootstrap-b1-full-corpus-test:
	bash scripts/bootstrap/verify_b1_full_language_corpus.sh

bootstrap-b1-parser-corpus-test:
	bash scripts/bootstrap/verify_b1_full_language_parser.sh

bootstrap-b3-test:
	./scripts/bootstrap/verify_b3_foundations.sh

bootstrap-vm-test:
	./scripts/bootstrap/verify_vm_platform.sh

bootstrap-clean-repo-test:
	./scripts/bootstrap/assert_clean_repo_root.sh

bootstrap-refactor-smoke-test:
	./scripts/bootstrap/run_zap_refactor_smoke.sh

bootstrap-non-rust-test:
	./scripts/bootstrap/verify_non_rust_seed_pipeline.sh

bootstrap-driver-contract-test:
	bash scripts/bootstrap/verify_compiler_driver_contract.sh

bootstrap-driver-module-test:
	bash scripts/bootstrap/verify_b4_driver_module_resolution_errors.sh

bootstrap-module-ownership-test:
	bash scripts/bootstrap/verify_b4_module_resolution_ownership.sh

bootstrap-frontend-ownership-test:
	bash scripts/bootstrap/verify_b4_frontend_ownership_slice.sh

bootstrap-backend-ownership-test: bootstrap-source-to-c-ownership-test
	bash scripts/bootstrap/verify_full_language_backend_ownership.sh

bootstrap-typed-ir-backend-ownership-test:
	bash scripts/bootstrap/verify_b4_typed_ir_backend_ownership.sh

bootstrap-source-to-c-ownership-test:
	bash scripts/bootstrap/verify_b4_source_to_c_ownership.sh

bootstrap-byte-determinism-test:
	./scripts/bootstrap/verify_b4_byte_determinism.sh

bootstrap-second-stage-test:
	./scripts/bootstrap/verify_b4_second_stage_rebuild.sh

bootstrap-three-stage-test:
	bash scripts/bootstrap/verify_b4_three_stage_self_hosting.sh

bootstrap-clean-env-test:
	./scripts/bootstrap/verify_b4_clean_environment.sh

bootstrap-self-rebuild-test: bootstrap-byte-determinism-test bootstrap-second-stage-test bootstrap-three-stage-test bootstrap-clean-env-test

bootstrap-b4-c-backend-test:
	bash scripts/bootstrap/verify_b4_c_backend_acceptance.sh

bootstrap-b4-c-backend-structure-test:
	bash scripts/bootstrap/verify_zap_c_backend_structure.sh

bootstrap-b4-c-backend-result-contract-test:
	bash scripts/bootstrap/verify_b4_c_backend_result_contract.sh

bootstrap-b4-c-backend-validation-parity-test:
	bash scripts/bootstrap/verify_b4_c_backend_validation_parity.sh

bootstrap-b3-bytecode-c-bridge-test:
	bash scripts/bootstrap/verify_b3_bytecode_c_bridge.sh

legacy-test:
	cd legacy && python3 -m unittest -v test_zap.py

legacy-parity:
	bash scripts/test_p001_parity.sh

legacy-parity-inventory:
	bash scripts/inventory_legacy_parity.sh

test: legacy-test native-test host-test bootstrap-test bootstrap-b1-test bootstrap-b1-arbitrary-test bootstrap-b1-full-corpus-test bootstrap-b1-parser-corpus-test bootstrap-b3-test bootstrap-vm-test bootstrap-clean-repo-test bootstrap-refactor-smoke-test bootstrap-non-rust-test bootstrap-driver-contract-test bootstrap-driver-module-test bootstrap-module-ownership-test bootstrap-frontend-ownership-test bootstrap-backend-ownership-test bootstrap-self-rebuild-test bootstrap-b4-c-backend-test bootstrap-b4-c-backend-structure-test bootstrap-b4-c-backend-result-contract-test bootstrap-b3-bytecode-c-bridge-test

package: native
	./package_release.sh x86_64-unknown-linux-gnu

# The Python prototype is optional reference tooling; native is the default runtime.
clean:
	cargo clean --manifest-path native/Cargo.toml
	rm -f bin/zepa bin/zepa.exe
	rm -rf dist
