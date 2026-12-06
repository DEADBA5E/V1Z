DEPS ?= /Users/noah/src/V1Z-deps
PROJECTM ?= $(CURDIR)/../../third_party/projectm
PATCH ?= $(CURDIR)/../../patches/projectm-deterministic.patch
STB ?= $(DEPS)/stb
LLVM_MINGW ?= $(DEPS)/llvm-mingw
WIN_SDL3 ?= $(DEPS)/sdl3-win
TEXTURES ?= $(HOME)/Library/Application Support/DEADCA7/CreamOfTheCrop/Textures
BUILD ?= build

FLOAT_FLAGS := -O2 -ffp-contract=off -fno-fast-math
PM_CMAKE := -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTING=OFF \
	-DENABLE_PLAYLIST=OFF -DENABLE_SDL_UI=OFF -DENABLE_SYSTEM_GLM=OFF -DENABLE_SYSTEM_PROJECTM_EVAL=OFF \
	-DCMAKE_C_FLAGS="$(FLOAT_FLAGS)" -DCMAKE_CXX_FLAGS="$(FLOAT_FLAGS)"
SOURCES := main.cpp ../common/audio.cpp
HEADERS := ../common/audio.h
CXXFLAGS := -std=c++17 $(FLOAT_FLAGS) -I../common -I$(STB)

MAC_CXX := clang++
MAC_PM := $(BUILD)/mac/projectm
MAC_LIBS := $(MAC_PM)/lib/libprojectM-4.a -L/opt/homebrew/lib -lSDL3 -framework OpenGL -Wl,-rpath,/opt/homebrew/lib

WIN_CXX := $(LLVM_MINGW)/bin/x86_64-w64-mingw32-clang++
WIN_PM := $(BUILD)/win/projectm
WIN_LIBS := $(WIN_PM)/lib/libprojectM-4.a $(WIN_SDL3)/lib/libSDL3.a -lopengl32 -lsetupapi -lwinmm -limm32 -lversion \
	-lole32 -loleaut32 -luuid -lgdi32 -lcfgmgr32 -lshell32 -luser32 -ladvapi32 -static

LINUX_CXX ?= c++
LINUX_PM := $(BUILD)/linux/projectm
LINUX_LIBS = $(LINUX_PM)/lib/libprojectM-4.a $(shell pkg-config --libs sdl3) -lGL -ldl -lpthread

.DELETE_ON_ERROR:
.PHONY: all mac win linux clean
all: mac win
mac: $(BUILD)/mac/pm-render $(BUILD)/mac/textures/.copied
win: $(BUILD)/win/pm-render.exe $(BUILD)/win/textures/.copied
linux: $(BUILD)/linux/pm-render

define projectm
$(BUILD)/$(1)/projectm/lib/libprojectM-4.a: $(PATCH)
	rm -rf $(BUILD)/$(1)/projectm-src $(BUILD)/$(1)/projectm-build $(BUILD)/$(1)/projectm
	cmake -E copy_directory $(PROJECTM) $(BUILD)/$(1)/projectm-src
	patch -d $(BUILD)/$(1)/projectm-src -p1 < $(PATCH)
	cmake -S $(BUILD)/$(1)/projectm-src -B $(BUILD)/$(1)/projectm-build $(PM_CMAKE) -DCMAKE_INSTALL_PREFIX=$(CURDIR)/$(BUILD)/$(1)/projectm $(2)
	cmake --build $(BUILD)/$(1)/projectm-build
	cmake --install $(BUILD)/$(1)/projectm-build
endef

$(eval $(call projectm,mac,-DCMAKE_OSX_DEPLOYMENT_TARGET=14.0))
$(eval $(call projectm,win,-DCMAKE_TOOLCHAIN_FILE=$(CURDIR)/mingw.cmake -DLLVM_MINGW=$(LLVM_MINGW)))
$(eval $(call projectm,linux,))

$(BUILD)/%/textures/.copied:
	@mkdir -p $(@D)
	if [ -d "$(TEXTURES)" ]; then cp "$(TEXTURES)"/* $(@D)/; fi
	touch $@

$(BUILD)/mac/pm-render: $(SOURCES) $(HEADERS) $(MAC_PM)/lib/libprojectM-4.a
	$(MAC_CXX) $(CXXFLAGS) -I$(MAC_PM)/include -I/opt/homebrew/include -o $@ $(SOURCES) $(MAC_LIBS)

$(BUILD)/win/pm-render.exe: $(SOURCES) $(HEADERS) $(WIN_PM)/lib/libprojectM-4.a $(WIN_SDL3)/lib/libSDL3.a
	$(WIN_CXX) $(CXXFLAGS) -DPROJECTM_STATIC_DEFINE -I$(WIN_PM)/include -I$(WIN_SDL3)/include -o $@ $(SOURCES) $(WIN_LIBS)

$(BUILD)/linux/pm-render: $(SOURCES) $(HEADERS) $(LINUX_PM)/lib/libprojectM-4.a
	$(LINUX_CXX) $(CXXFLAGS) -I$(LINUX_PM)/include $(shell pkg-config --cflags sdl3) -o $@ $(SOURCES) $(LINUX_LIBS)

clean:
	rm -rf $(BUILD)
