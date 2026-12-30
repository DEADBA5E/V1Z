UNAME     := $(shell uname -s)
CONFIG    ?= release
GO        ?= $(shell command -v go 2>/dev/null || echo $(HOME)/.local/go/bin/go)
NUC       ?= nuc
NUC_WIN   ?= nuc-win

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
L1NK_VERSION := v0.0.0-20261228191947-d1c65a388544
L1NK_OS      ?= $(shell $(GO) env GOOS)
L1NK_ARCH    ?= $(shell $(GO) env GOARCH)
L1NK_OUT     ?= target/release
L1NK_CGO     ?= 0
L1NK_GOPATH   = $(CURDIR)/build/l1nk/$(L1NK_OS)-$(L1NK_ARCH)
V1Z_ARGS  ?= --connector HDMI-A-2 --art $$HOME/v1z-rust/assets/artwork --art $$HOME/hud-spike/src/assets/cover-angles.jpg
WIN_ARGS  ?= --fullscreen

COMMA := ,
ifeq ($(UNAME),Darwin)
RS_FEATURES :=
VKD3D_PREFIX ?= $(HOME)/src/V1Z-deps/prefix
else
RS_FEATURES := --features wpe$(if $(filter 1,$(CEF)),$(COMMA)cef)
VKD3D_PREFIX ?= $(HOME)/v1z-rust-deps/prefix
endif
export VKD3D_PREFIX

DEPS          ?= $(HOME)/src/V1Z-deps
VKD3D_SRC     ?= $(DEPS)/vkd3d-dl/vkd3d-2.2
SPIRV_HEADERS := vulkan-sdk-1.4.370.0
WASI_SDK_VERSION := 35
WASI_SDK_CLANG   := 23

ifeq ($(UNAME),Darwin)
SPIRV_INCLUDE ?= $(shell brew --prefix 2>/dev/null)/include
FLEX          := $(shell brew --prefix 2>/dev/null)/opt/flex/bin/flex
BISON         := $(shell brew --prefix 2>/dev/null)/opt/bison/bin/bison
else
SPIRV_INCLUDE ?= $(DEPS)/SPIRV-Headers/include
FLEX          ?= flex
BISON         ?= bison
WASI_SDK      ?= $(DEPS)/wasi-sdk
WASI_SDK_ARCH := $(subst aarch64,arm64,$(shell uname -m))
export WASM_CLANG    ?= $(WASI_SDK)/bin/clang
export WASM_AR       ?= $(WASI_SDK)/bin/llvm-ar
export WASI_SYSROOT  ?= $(WASI_SDK)/share/wasi-sysroot
export WASI_RUNTIMES ?= $(WASI_SYSROOT)
export WASI_CXX_LIBS ?= $(WASI_SYSROOT)/lib/wasm32-wasip1/noeh
export WASI_BUILTINS ?= $(WASI_SDK)/lib/clang/$(WASI_SDK_CLANG)/lib/wasm32-unknown-wasip1
endif
export VKD3D_SRC SPIRV_INCLUDE

.PHONY: all backend frontend run run-backend projectm install deploy clean distclean help
.PHONY: check check-rust check-engine check-web engine-deps hud-web viz-web web-deps site site-dev site-server site-serve site-install site-deploy v1z-rs v1z-app l1nk nuc-rs nuc-restore win-rs win-stop pipeline-gif survey presets-json

all: $(ALL)

help:
	@printf "Targets:\n"
	@printf "  make backend      Build the v1z renderer ($(BACKEND)) for this OS\n"
	@printf "  make frontend     Build the Mac app ($(APP))\n"
	@printf "  make run          Build and open the Mac app\n"
	@printf "  make run-backend  Build and run v1z in a window (development)\n"
	@printf "  make install      Linux: install v1z and its systemd user unit\n"
	@printf "  make deploy       Sync to $(NUC), build, install and restart v1z there\n"
	@printf "  make web-deps     Install the toolchain for the browser renderer (Homebrew on macOS, wasi-sdk on Linux)\n"
	@printf "  make viz-web      Build the browser renderer (WebAssembly + WebGPU) into the HUD at /viz\n"
	@printf "  make site         Build the landing page into web/site/dist\n"
	@printf "  make site-dev     Serve the landing page with live reload (run make site-serve for /library)\n"
	@printf "  make site-serve   Build the site and serve it with the Go server on :8000, presets included\n"
	@printf "  make site-install Build the site, renderer and server here and run them as the deadv1z user service\n"
	@printf "  make site-deploy  Have $(SITE_HOST) fetch the pushed branch and run make site-install\n"
	@printf "  make v1z-rs       Build the Rust visualizer ($(V1Z_RS)) with the embedded HUD\n"
	@printf "  make v1z-app      Build target/release/V1Z.app, which runs on any Mac by itself (CEF=1 for web layers)\n"
	@printf "  make l1nk         Build the Pro DJ Link listener v1z runs, into $(L1NK_OUT)\n"
	@printf "  make nuc-rs     Sync to $(NUC), build, take the projector and run the Rust visualizer\n"
	@printf "  make nuc-restore  Stop the Rust visualizer on $(NUC) and restart the normal stack\n"
	@printf "  make win-rs       Sync to $(NUC_WIN), build there and run the visualizer on its desktop\n"
	@printf "  make win-stop     Stop the visualizer on $(NUC_WIN)\n"
	@printf "  make survey       Profile presets headless (load, switch and frame cost, brightness, flashing) into $(SURVEY)\n"
	@printf "  make check        Lint and test the Rust crates and the web pages, as CI does (check-rust, check-engine, check-web)\n"
	@printf "  make presets-json Tag presets from $(SURVEY_RESULTS) into assets/presets.json, read by auto-switch\n"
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

VKD3D_GEN   := $(VKD3D_SRC)/libs/vkd3d-shader/hlsl.tab.c

web-deps:
ifeq ($(UNAME),Darwin)
	brew install llvm lld wasi-libc wasi-runtimes spirv-headers bison flex
else
	test -x $(WASI_SDK)/bin/clang || { mkdir -p $(DEPS) && rm -rf $(WASI_SDK) && \
		curl -fsSL https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$(WASI_SDK_VERSION)/wasi-sdk-$(WASI_SDK_VERSION).0-$(WASI_SDK_ARCH)-linux.tar.gz | tar -xz -C $(DEPS) && \
		mv $(DEPS)/wasi-sdk-$(WASI_SDK_VERSION).0-$(WASI_SDK_ARCH)-linux $(WASI_SDK); }
endif
	rustup target add wasm32-unknown-unknown
	cargo install wasm-bindgen-cli --version $(WASM_BINDGEN_VERSION) --locked
	$(MAKE) engine-deps

engine-deps: $(VKD3D_GEN)
ifneq ($(UNAME),Darwin)
	test -d $(DEPS)/SPIRV-Headers || git clone -q --depth 1 -b $(SPIRV_HEADERS) https://github.com/KhronosGroup/SPIRV-Headers $(DEPS)/SPIRV-Headers
endif

$(VKD3D_GEN): third_party/vkd3d.patch
	rm -rf $(VKD3D_SRC)
	mkdir -p $(dir $(VKD3D_SRC))
	curl -fsSL https://dl.winehq.org/vkd3d/source/vkd3d-2.2.tar.xz | tar -xJ -C $(dir $(VKD3D_SRC))
	patch -d $(VKD3D_SRC) -p1 < third_party/vkd3d.patch
	echo '#define VKD3D_VCS_ID ""' > $(VKD3D_SRC)/include/private/vkd3d_version.h
	cd $(VKD3D_SRC) && for g in preproc hlsl; do \
		$(FLEX) -o libs/vkd3d-shader/$$g.yy.c libs/vkd3d-shader/$$g.l && \
		$(BISON) -d -o libs/vkd3d-shader/$$g.tab.c libs/vkd3d-shader/$$g.y || exit 1; \
	done

PURE_CRATES   := autopilot dmx droid hud hudlayer mix prodjlink render scene scenes tracker whep
ENGINE_CRATES := milkdrop show stage v1z

check: check-rust check-engine check-web

check-rust:
	cargo clippy --locked $(addprefix -p ,$(PURE_CRATES)) --all-targets -- -D warnings
	cargo test --locked $(addprefix -p ,$(PURE_CRATES))

check-engine: export VKD3D_STATIC = 1
check-engine: engine-deps
	cargo clippy --locked $(addprefix -p ,$(ENGINE_CRATES)) --lib --bins --tests -- -D warnings
	cargo test --locked $(addprefix -p ,$(ENGINE_CRATES)) --lib --bins

check-web: web/hud/node_modules web/site/node_modules
	cd web/hud && npx tsc --noEmit && npx vitest run
	cd web/site && npx tsc --noEmit && npx vitest run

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
SITE_BRANCH ?= $(shell git rev-parse --abbrev-ref HEAD)
SITE_SERVER := build/deadv1z

site-server:
	go build -o $(SITE_SERVER) ./web/server/cmd/server

site-serve: site site-server
	./$(SITE_SERVER) -site web/site/dist

site-install: site
	go build -o $(HOME)/bin/deadv1z.new ./web/server/cmd/server
	rsync -a --delete web/site/dist/ $(HOME)/site/
	mv $(HOME)/bin/deadv1z.new $(HOME)/bin/deadv1z
	install -D -m 644 web/server/deadv1z.service $(HOME)/.config/systemd/user/deadv1z.service
	systemctl --user daemon-reload
	systemctl --user disable --now v1z-site 2>/dev/null || true
	systemctl --user enable deadv1z
	systemctl --user restart deadv1z
	systemctl --user is-active deadv1z

site-deploy:
	@test "$(SITE_BRANCH)" != HEAD || { echo "site-deploy: check out a pushed branch, or set SITE_BRANCH"; exit 1; }
	ssh $(SITE_HOST) 'cd src/V1Z && git fetch -q origin $(SITE_BRANCH) && git checkout -q -B $(SITE_BRANCH) FETCH_HEAD && PATH=$$HOME/.local/node/bin:$$HOME/.cargo/bin:$$PATH make web-deps site-install'

hud-web: web/hud/node_modules
	cd web/hud && npm run build

l1nk:
	mkdir -p $(L1NK_OUT)
	cache="$$($(GO) env GOMODCACHE)" && CGO_ENABLED=$(L1NK_CGO) GOBIN= GOFLAGS= GOMODCACHE="$$cache" GOPATH=$(L1NK_GOPATH) GOOS=$(L1NK_OS) GOARCH=$(L1NK_ARCH) \
		$(GO) install -trimpath -ldflags "-s -w" github.com/DEADBA5E/L1NK/cmd/l1nk@$(L1NK_VERSION)
	install -m 755 "$$(find $(L1NK_GOPATH)/bin -type f -name 'l1nk*')" $(L1NK_OUT)/

v1z-rs: l1nk
	PKG_CONFIG_PATH=$(WPE_PREFIX)/lib/pkgconfig cargo build --release -p v1z $(RS_FEATURES)

v1z-app: export MACOSX_DEPLOYMENT_TARGET ?= 14.0
v1z-app: export VKD3D_STATIC = 1
v1z-app: l1nk hud-web $(VKD3D_GEN)
	cargo build --release -p v1z --target-dir target/app $(if $(filter 1,$(CEF)),--features cef)
	cp $(L1NK_OUT)/l1nk target/app/release/
	CEF=$(CEF) crates/v1z/bundle.sh target/app/release/v1z target/release/V1Z.app

nuc-rs: viz-web hud-web
	rsync -a --delete --exclude .git --exclude /target --exclude node_modules --exclude /build --exclude /run --exclude /third_party/projectm ./ $(NUC):v1z-rust/
	ssh $(NUC) 'cd v1z-rust && PATH=$$HOME/.cargo/bin:$$PATH make v1z-rs WPE_PREFIX=$$HOME/hud-spike/deps/wpe-prefix CEF=$(CEF) && crates/v1z/nuc.sh start $(V1Z_ARGS)'

nuc-restore:
	ssh $(NUC) 'v1z-rust/crates/v1z/nuc.sh restore'

win-rs: hud-web
	$(MAKE) l1nk L1NK_OS=windows L1NK_ARCH=amd64 L1NK_OUT=build/win
	COPYFILE_DISABLE=1 tar -czf - --exclude ./.git --exclude ./target --exclude node_modules --exclude ./build --exclude ./run --exclude ./third_party/projectm . | \
		ssh $(NUC_WIN) 'New-Item -Force -ItemType Directory V1Z | Out-Null; tar -xzf - -C V1Z'
	ssh $(NUC_WIN) 'New-Item -Force -ItemType Directory V1Z\target\release | Out-Null; powershell -ExecutionPolicy Bypass -File V1Z\crates\v1z\win.ps1 stop'
	scp -q build/win/l1nk.exe $(NUC_WIN):V1Z/target/release/l1nk.exe
	ssh $(NUC_WIN) 'cd V1Z; cargo build --release -p v1z; if ($$LASTEXITCODE) { exit 1 }; powershell -ExecutionPolicy Bypass -File crates\v1z\win.ps1 start $(WIN_ARGS)'

win-stop:
	ssh $(NUC_WIN) 'powershell -ExecutionPolicy Bypass -File V1Z\crates\v1z\win.ps1 stop'

PRESETS         ?= $(HOME)/Library/Application Support/DEADCA7/CreamOfTheCrop/Presets
PIPELINE        := build/pipeline
PIPELINE_PRESET := Reaction/Mountains/cope - the drain to heaven.milk
PIPELINE_TRACK  := https://archive.org/download/The_WIRED_CD_Rip_Sample_Mash_Share-2769/The_Rapture_-_12_-_Sister_Saviour_Blackstrobe_Remix.mp3

$(PIPELINE)/track.s16:
	mkdir -p $(PIPELINE)
	curl -fsSL -o $(PIPELINE)/track.mp3 "$(PIPELINE_TRACK)"
	ffmpeg -loglevel error -y -i $(PIPELINE)/track.mp3 -f s16le -ac 2 -ar 48000 $@

SURVEY      ?= build/survey
SURVEY_ARGS ?= -sample 200

survey: $(PIPELINE)/track.s16
	cargo build --release -p milkdrop --example md-survey
	mkdir -p $(SURVEY)
	for i in $$(seq 100); do MESA_SHADER_CACHE_MAX_SIZE=4G LD_LIBRARY_PATH=$(VKD3D_PREFIX)/lib target/release/examples/md-survey -presets "$(PRESETS)" -audio $< \
		-out $(SURVEY)/survey.jsonl -posters $(SURVEY)/posters $(SURVEY_ARGS) && break; done

SURVEY_RESULTS ?= $(SURVEY)/survey.jsonl

presets-json:
	cargo run -q --release -p milkdrop --example md-classify -- $(SURVEY_RESULTS) > assets/presets.json.new
	mv assets/presets.json.new assets/presets.json

pipeline-gif: $(PIPELINE)/track.s16
	rm -rf $(PIPELINE)/frames && mkdir -p $(PIPELINE)/frames docs
	cargo run --release -p milkdrop --example md-stages -- -preset "$(PRESETS)/$(PIPELINE_PRESET)" \
		-audio $< -start 90 -frames 90 -fps 15 -out $(PIPELINE)/frames
	ffmpeg -loglevel error -y -framerate 15 -i $(PIPELINE)/frames/%04d.png -vf \
		"scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=192:stats_mode=full[p];[b][p]paletteuse=dither=none" docs/pipeline.gif
