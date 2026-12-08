UNAME     := $(shell uname -s)
CONFIG    ?= release
GO        ?= $(shell command -v go 2>/dev/null || echo $(HOME)/.local/go/bin/go)
NUC       ?= nuc

PM_SRC    := third_party/projectm
PM_BUILD  := build/projectm
PM_PREFIX := $(CURDIR)/build/projectm-install
PM_LIB    := $(PM_PREFIX)/lib/libprojectM-4.a
BACKEND   := build/v1z
APP       := build/V1Z.app
UNIT_DIR  := $(HOME)/.config/systemd/user

ifeq ($(UNAME),Darwin)
PM_FLAGS := -DCMAKE_OSX_DEPLOYMENT_TARGET=14.0
ALL      := backend frontend
else
ALL      := backend
endif

V1Z_RS    := target/release/v1z
V1Z_ARGS  ?= --connector HDMI-A-2 --art $$HOME/v1z-rust/assets/artwork --art $$HOME/hud-spike/src/assets/cover-angles.jpg

ifeq ($(UNAME),Darwin)
RS_FEATURES :=
VKD3D_PREFIX ?= $(HOME)/src/V1Z-deps/prefix
else
RS_FEATURES := --features wpe
VKD3D_PREFIX ?= $(HOME)/v1z-rust-deps/prefix
endif
export VKD3D_PREFIX

.PHONY: all backend frontend run run-backend projectm install deploy clean distclean help
.PHONY: hud-web viz-web v1z-rs nuc-rs nuc-restore

all: $(ALL)

help:
	@printf "Targets:\n"
	@printf "  make backend      Build the v1z renderer ($(BACKEND)) for this OS\n"
	@printf "  make frontend     Build the Mac app ($(APP))\n"
	@printf "  make run          Build and open the Mac app\n"
	@printf "  make run-backend  Build and run v1z in a window (development)\n"
	@printf "  make install      Linux: install v1z and its systemd user unit\n"
	@printf "  make deploy       Sync to $(NUC), build, install and restart v1z there\n"
	@printf "  make viz-web      Build the browser renderer (WebAssembly + WebGPU) into the HUD at /viz\n"
	@printf "  make v1z-rs       Build the Rust visualizer ($(V1Z_RS)) with the embedded HUD\n"
	@printf "  make nuc-rs       Sync to $(NUC), build, take the projector and run the Rust visualizer\n"
	@printf "  make nuc-restore  Stop the Rust visualizer on $(NUC) and restart the normal stack\n"
	@printf "  make clean        Remove app and backend builds (keeps projectM)\n"
	@printf "  make distclean    Remove everything under build/ and .build/\n"

$(PM_SRC)/CMakeLists.txt:
	git submodule update --init --recursive

projectm: $(PM_LIB)

$(PM_LIB): | $(PM_SRC)/CMakeLists.txt
	cmake -S $(PM_SRC) -B $(PM_BUILD) -G Ninja \
		-DCMAKE_BUILD_TYPE=Release \
		-DCMAKE_INSTALL_PREFIX="$(PM_PREFIX)" \
		-DCMAKE_INSTALL_LIBDIR=lib \
		-DBUILD_SHARED_LIBS=OFF \
		-DBUILD_TESTING=OFF \
		-DENABLE_PLAYLIST=OFF \
		-DENABLE_SDL_UI=OFF \
		-DENABLE_MACOS_FRAMEWORK=OFF \
		-DENABLE_SYSTEM_GLM=OFF \
		-DENABLE_SYSTEM_PROJECTM_EVAL=OFF $(PM_FLAGS)
	cmake --build $(PM_BUILD)
	cmake --install $(PM_BUILD)

backend: $(PM_LIB)
	cd backend && CGO_CPPFLAGS="-I$(PM_PREFIX)/include" CGO_LDFLAGS="-L$(PM_PREFIX)/lib" $(GO) build -tags projectm -o ../$(BACKEND) .

frontend: $(PM_LIB)
	cd frontend && swift build -c $(CONFIG) --product V1Z
	frontend/scripts/bundle.sh "$$(cd frontend && swift build -c $(CONFIG) --show-bin-path)/V1Z" $(APP)

run: frontend
	open $(APP)

run-backend: backend
	./$(BACKEND) -windowed

install: backend
	install -m 755 $(BACKEND) $(HOME)/.local/bin/v1z
	install -d $(UNIT_DIR)
	install -m 644 backend/v1z.service $(UNIT_DIR)/v1z.service
	systemctl --user daemon-reload

deploy:
	rsync -a --delete --exclude .git --exclude build --exclude .build --exclude .swiftpm ./ $(NUC):V1Z/
	ssh $(NUC) 'cd V1Z && make install && systemctl --user restart v1z && systemctl --user is-active v1z'

clean:
	rm -rf $(APP) $(BACKEND) frontend/.build

distclean:
	rm -rf build .build frontend/.build

web/hud/node_modules: web/hud/package-lock.json
	cd web/hud && npm ci

WASM_BINDGEN ?= $(HOME)/.cargo/bin/wasm-bindgen
VIZ_OUT      := web/hud/public/viz

viz-web:
	cargo build -p web --target wasm32-unknown-unknown --profile web
	$(WASM_BINDGEN) --target web --no-typescript --out-dir $(VIZ_OUT) target/wasm32-unknown-unknown/web/web.wasm

hud-web: web/hud/node_modules
	cd web/hud && npm run build

v1z-rs:
	PKG_CONFIG_PATH=$(WPE_PREFIX)/lib/pkgconfig cargo build --release -p v1z $(RS_FEATURES)

nuc-rs: viz-web hud-web
	rsync -a --delete --exclude .git --exclude /target --exclude node_modules --exclude /build --exclude /run --exclude /third_party/projectm ./ $(NUC):v1z-rust/
	ssh $(NUC) 'cd v1z-rust && PATH=$$HOME/.cargo/bin:$$PATH make v1z-rs WPE_PREFIX=$$HOME/hud-spike/deps/wpe-prefix && crates/v1z/nuc.sh start $(V1Z_ARGS)'

nuc-restore:
	ssh $(NUC) 'v1z-rust/crates/v1z/nuc.sh restore'
