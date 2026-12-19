.SILENT:

help:
	echo "run: runs the program in place"
	echo "build-release: builds the relase binary and moves it to the current directory so you can put it where ever"
	echo "clean: runs the cargo clean"
	echo "help: it shows you this message - I hope this helps"

run: 
	cargo run

build-release:
	cargo build -r
	mv "$(PWD)/target/release/wallpaper-rs" "$(PWD)"

clean:
	cargo clean

.PHONY: build-release clean help run

