.PHONY: all static musl clean help

help:
	@echo "Available targets:"
	@echo "  all     - Build in release mode"
	@echo "  static  - Build a static binary for x86_64-unknown-linux-gnu"
	@echo "  musl    - Build a fully static binary for x86_64-unknown-linux-musl (requires: rustup target add x86_64-unknown-linux-musl)"
	@echo "  clean   - Clean build artifacts"

all:
	cargo build --release

static:
	RUSTFLAGS="-C target-feature=+crt-static" \
	cargo build --release --features all_formats --target x86_64-unknown-linux-gnu
	@echo "Binary generated at target/x86_64-unknown-linux-gnu/release/untracker"
	@echo "Checking dynamic dependencies:"
	@ldd target/x86_64-unknown-linux-gnu/release/untracker || echo "Statically linked"

musl:
	RUSTFLAGS="-C target-feature=+crt-static" \
	cargo build --release --features all_formats --target x86_64-unknown-linux-musl
	@echo "Fully static binary generated at target/x86_64-unknown-linux-musl/release/untracker"
	@echo "Checking dynamic dependencies:"
	@ldd target/x86_64-unknown-linux-musl/release/untracker || echo "Statically linked"

clean:
	cargo clean
