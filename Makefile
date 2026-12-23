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

DEPS          ?= $(HOME)/src/V1Z-deps
VKD3D_SRC     ?= $(DEPS)/vkd3d-dl/vkd3d-2.2
SPIRV_INCLUDE ?= $(shell brew --prefix 2>/dev/null)/include
export VKD3D_SRC SPIRV_INCLUDE

.PHONY: all backend frontend run run-backend projectm install deploy clean distclean help
.PHONY: hud-web viz-web web-deps site site-dev site-server site-serve site-deploy v1z-rs nuc-rs nuc-restore pipeline-gif

all: $(ALL)

help:
	@printf "Targets:\n"
	@printf "  make backend      Build the v1z renderer ($(BACKEND)) for this OS\n"
	@printf "  make frontend     Build the Mac app ($(APP))\n"
	@printf "  make run          Build and open the Mac app\n"
	@printf "  make run-backend  Build and run v1z in a window (development)\n"
	@printf "  make install      Linux: install v1z and its systemd user unit\n"
	@printf "  make deploy       Sync to $(NUC), build, install and restart v1z there\n"
	@printf "  make web-deps     Install the toolchain for the browser renderer (macOS, Homebrew)\n"
	@printf "  make viz-web      Build the browser renderer (WebAssembly + WebGPU) into the HUD at /viz\n"
	@printf "  make site         Build the landing page into web/site/dist\n"
	@printf "  make site-dev     Serve the landing page with live reload (run make site-serve for /library)\n"
	@printf "  make site-serve   Build the site and serve it with the Go server on :8000, presets included\n"
	@printf "  make site-deploy  Build the site and server and install them on $(SITE_HOST)\n"
	@printf "  make v1z-rs       Build the Rust visualizer ($(V1Z_RS)) with the embedded HUD\n"
	@printf "  make nuc-rs       Sync to $(NUC), build, take the projector and run the Rust visualizer\n"
	@printf "  make nuc-restore  Stop the Rust visualizer on $(NUC) and restart the normal stack\n"
	@printf "  make pipeline-gif Render docs/pipeline.gif, the README's stage-by-stage MilkDrop movie\n"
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

WASM_BINDGEN_VERSION := $(shell awk '/^name = "wasm-bindgen"$$/ { getline; gsub(/"/, "", $$3); print $$3 }' Cargo.lock)

BREW_PREFIX := $(shell brew --prefix 2>/dev/null)
VKD3D_GEN   := $(VKD3D_SRC)/libs/vkd3d-shader/hlsl.tab.c

web-deps:
	brew install llvm lld wasi-libc wasi-runtimes spirv-headers bison flex
	rustup target add wasm32-unknown-unknown
	cargo install wasm-bindgen-cli --version $(WASM_BINDGEN_VERSION) --locked
	$(MAKE) $(VKD3D_GEN)

$(VKD3D_GEN): third_party/vkd3d.patch
	rm -rf $(VKD3D_SRC)
	mkdir -p $(dir $(VKD3D_SRC))
	curl -fsSL https://dl.winehq.org/vkd3d/source/vkd3d-2.2.tar.xz | tar -xJ -C $(dir $(VKD3D_SRC))
	patch -d $(VKD3D_SRC) -p1 < third_party/vkd3d.patch
	echo '#define VKD3D_VCS_ID ""' > $(VKD3D_SRC)/include/private/vkd3d_version.h
	cd $(VKD3D_SRC) && for g in preproc hlsl; do \
		$(BREW_PREFIX)/opt/flex/bin/flex -o libs/vkd3d-shader/$$g.yy.c libs/vkd3d-shader/$$g.l && \
		$(BREW_PREFIX)/opt/bison/bin/bison -d -o libs/vkd3d-shader/$$g.tab.c libs/vkd3d-shader/$$g.y || exit 1; \
	done

viz-web:
	cargo build -p web --target wasm32-unknown-unknown --profile web
	$(WASM_BINDGEN) --target web --no-typescript --out-dir $(VIZ_OUT) target/wasm32-unknown-unknown/web/web.wasm

web/site/node_modules: web/site/package-lock.json
	cd web/site && npm ci

site: viz-web web/site/node_modules
	cd web/site && npm run build

site-dev: viz-web web/site/node_modules
	cd web/site && npm run dev

SITE_HOST   ?= deadv1z.exe.xyz
SITE_SERVER := build/deadv1z

site-server:
	go build -o $(SITE_SERVER) ./web/server/cmd/server

site-serve: site site-server
	./$(SITE_SERVER) -site web/site/dist

site-deploy: site
	GOOS=linux GOARCH=amd64 go build -o build/deadv1z-linux ./web/server/cmd/server
	rsync -a --delete web/site/dist/ $(SITE_HOST):site/
	rsync -a build/deadv1z-linux $(SITE_HOST):bin/deadv1z
	rsync -a web/server/deadv1z.service $(SITE_HOST):.config/systemd/user/deadv1z.service
	ssh $(SITE_HOST) 'systemctl --user daemon-reload && systemctl --user disable --now v1z-site 2>/dev/null; systemctl --user enable deadv1z && systemctl --user restart deadv1z && systemctl --user is-active deadv1z'

hud-web: web/hud/node_modules
	cd web/hud && npm run build

v1z-rs:
	PKG_CONFIG_PATH=$(WPE_PREFIX)/lib/pkgconfig cargo build --release -p v1z $(RS_FEATURES)

nuc-rs: viz-web hud-web
	rsync -a --delete --exclude .git --exclude /target --exclude node_modules --exclude /build --exclude /run --exclude /third_party/projectm ./ $(NUC):v1z-rust/
	ssh $(NUC) 'cd v1z-rust && PATH=$$HOME/.cargo/bin:$$PATH make v1z-rs WPE_PREFIX=$$HOME/hud-spike/deps/wpe-prefix && crates/v1z/nuc.sh start $(V1Z_ARGS)'

nuc-restore:
	ssh $(NUC) 'v1z-rust/crates/v1z/nuc.sh restore'

PRESETS         ?= $(HOME)/Library/Application Support/DEADCA7/CreamOfTheCrop/Presets
PIPELINE        := build/pipeline
PIPELINE_PRESET := Reaction/Mountains/cope - the drain to heaven.milk
PIPELINE_TRACK  := https://archive.org/download/The_WIRED_CD_Rip_Sample_Mash_Share-2769/The_Rapture_-_12_-_Sister_Saviour_Blackstrobe_Remix.mp3

$(PIPELINE)/track.s16:
	mkdir -p $(PIPELINE)
	curl -fsSL -o $(PIPELINE)/track.mp3 "$(PIPELINE_TRACK)"
	ffmpeg -loglevel error -y -i $(PIPELINE)/track.mp3 -f s16le -ac 2 -ar 48000 $@

pipeline-gif: $(PIPELINE)/track.s16
	rm -rf $(PIPELINE)/frames && mkdir -p $(PIPELINE)/frames docs
	cargo run --release -p milkdrop --example md-stages -- -preset "$(PRESETS)/$(PIPELINE_PRESET)" \
		-audio $< -start 90 -frames 90 -fps 15 -out $(PIPELINE)/frames
	ffmpeg -loglevel error -y -framerate 15 -i $(PIPELINE)/frames/%04d.png -vf \
		"scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=192:stats_mode=full[p];[b][p]paletteuse=dither=none" docs/pipeline.gif
