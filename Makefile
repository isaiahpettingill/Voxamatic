WASM_CC ?= clang
game.wasm: examples/pier.c sdk/vox.h
	$(WASM_CC) --target=wasm32 -ffreestanding -nostdlib -Os -Isdk -Wl,--no-entry,--export=update,--export-if-defined=init,--export-if-defined=input,--allow-undefined -o $@ $<
