PREFIX ?= /usr/local
BINDIR = $(DESTDIR)$(PREFIX)/bin

.PHONY: all build test check install uninstall clean

all: build

build:
	cargo build --release

test:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test
	bash -n install.sh
	@echo "All tests and syntax checks passed."

check:
	cargo check
	bash -n install.sh
	@echo "All static checks passed."

install: build
	install -d $(BINDIR)
	install -m 755 target/release/syslens $(BINDIR)/syslens
	@echo "Installed syslens to $(BINDIR)/syslens"

uninstall:
	rm -f $(BINDIR)/syslens
	@echo "Removed $(BINDIR)/syslens"

clean:
	cargo clean
