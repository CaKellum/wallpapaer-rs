.SILENT:

help:
	echo "this is the help script"

run: 
	cargo run

build-release:
	cargo build -r
	mv "$(PWD)/target/release/wallpaper-rs" "$(PWD)"

clean:
	cargo clean

.PHONY: build-release clean help run

