UNAME     := $(shell uname -s)
CONFIG    ?= release
GO        ?= $(shell command -v go 2>/dev/null || echo $(HOME)/.local/go/bin/go)
NUC       ?= nuc

PM_SRC    := third_party/projectm
PM_BUILD  := build/projectm-warp
PM_PATCHED := build/projectm-source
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

.PHONY: all backend frontend run run-backend projectm install deploy clean distclean help

all: $(ALL)

help:
	@printf "Targets:\n"
	@printf "  make backend      Build the v1z renderer ($(BACKEND)) for this OS\n"
	@printf "  make frontend     Build the Mac app ($(APP))\n"
	@printf "  make run          Build and open the Mac app\n"
	@printf "  make run-backend  Build and run v1z in a window (development)\n"
	@printf "  make install      Linux: install v1z and its systemd user unit\n"
	@printf "  make deploy       Sync to $(NUC), build, install and restart v1z there\n"
	@printf "  make clean        Remove app and backend builds (keeps projectM)\n"
	@printf "  make distclean    Remove everything under build/ and .build/\n"

$(PM_SRC)/CMakeLists.txt:
	git submodule update --init --recursive

projectm: $(PM_LIB)

$(PM_LIB): patches/projectm-warp.patch | $(PM_SRC)/CMakeLists.txt
	rm -rf $(PM_PATCHED)
	cmake -E copy_directory $(PM_SRC) $(PM_PATCHED)
	patch -d $(PM_PATCHED) -p1 < patches/projectm-warp.patch
	cmake -S $(PM_PATCHED) -B $(PM_BUILD) -G Ninja \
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
