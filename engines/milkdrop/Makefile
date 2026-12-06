DEPS ?= /Users/noah/src/V1Z-deps
MD3 ?= $(DEPS)/md3-port/code
MD2 ?= $(DEPS)/md225c-port
EVAL ?= $(firstword $(wildcard $(CURDIR)/../../third_party/projectm/vendor/projectm-eval) /Users/noah/src/V1Z/third_party/projectm/vendor/projectm-eval)
TEXTURES ?= $(HOME)/Library/Application Support/DEADCA7/CreamOfTheCrop/Textures
BUILD ?= build

MILKDROP_SOURCES := plugin milkdropfs state utility support texmgr fft pluginshell menu dxcontext
EVAL_SOURCES := $(EVAL)/projectm-eval/Compiler.c $(EVAL)/projectm-eval/Scanner.c $(EVAL)/projectm-eval/CompileContext.c \
	$(EVAL)/projectm-eval/CompilerFunctions.c $(EVAL)/projectm-eval/ExpressionTree.c $(EVAL)/projectm-eval/MemoryBuffer.c \
	$(EVAL)/projectm-eval/TreeFunctions.c $(EVAL)/projectm-eval/TreeVariables.c $(EVAL)/projectm-eval/api/projectm-eval.c \
	$(EVAL)/ns-eel2-shim/ns-eel.c
PORT_SOURCES := compat/runtime.cpp d3dx/d3dx9.cpp d3dx/shader.cpp host/main.cpp ../common/audio.cpp

FLOAT_FLAGS := -O2 -ffp-contract=off -fno-fast-math
CFLAGS_COMMON := $(FLOAT_FLAGS) -DPRJM_F_SIZE=8 -DEEL_F_SIZE=8 -I$(EVAL) -I$(EVAL)/projectm-eval -I$(EVAL)/projectm-eval/api -w
CXXFLAGS_COMMON := -std=c++17 $(FLOAT_FLAGS) -include compat/md3compat.h -Icompat -Id3dx -I../common -I$(MD3)/vis_milk2 -I$(DEPS)/stb -I$(BUILD)/gen
MILKDROP_FLAGS := -fms-extensions -Wno-address-of-temporary -w

MAC_CC := clang
MAC_CXX := clang++
MAC_INCLUDES := -Icompat/win32 -I$(DEPS)/dxvk/include/native/windows -I$(DEPS)/dxvk/include/native/directx -I$(DEPS)/prefix/include/vkd3d -I/opt/homebrew/include
MAC_LIBS := -L$(BUILD)/mac -ldxvk_d3d9 $(DEPS)/prefix/lib/libvkd3d-shader.a -L/opt/homebrew/lib -lSDL3 -Wl,-rpath,@executable_path -Wl,-rpath,/opt/homebrew/lib

WIN_CC := $(DEPS)/llvm-mingw/bin/x86_64-w64-mingw32-clang
WIN_CXX := $(DEPS)/llvm-mingw/bin/x86_64-w64-mingw32-clang++
WIN_VKD3D := $(DEPS)/vkd3d-dl/vkd3d-2.2-win
WIN_INCLUDES := -DLIBVKD3D_SHADER_SOURCE -I$(WIN_VKD3D)/include -Wno-microsoft-exception-spec
WIN_LIBS := $(WIN_VKD3D)/.libs/libvkd3d-shader.a $(WIN_VKD3D)/.libs/libvkd3d-common.a -ld3d9 -lgdi32 -lshlwapi -lshell32 -lole32 -luuid -static

MAC_OBJ := $(BUILD)/mac/obj
WIN_OBJ := $(BUILD)/win/obj
MILKDROP_OBJS = $(addprefix $(1)/milkdrop/,$(addsuffix .o,$(MILKDROP_SOURCES)))
EVAL_OBJS = $(addprefix $(1)/eval/,$(notdir $(EVAL_SOURCES:.c=.o)))
PORT_OBJS = $(addprefix $(1)/port/,$(notdir $(PORT_SOURCES:.cpp=.o)))

MD2_SOURCES := plugin milkdropfs state utility support texmgr fft pluginshell menu
MD2_PORT_SOURCES := md2/dxcontext.cpp md2/shell.cpp compat/runtime.cpp host/main.cpp
MD2_SHARED_OBJS := d3dx9.o shader.o audio.o
MD2_CXXFLAGS := -std=c++17 $(FLOAT_FLAGS) -include md2/md2compat.h -DMD2_ENGINE -Icompat -Imd2 -Id3dx -I../common -I$(MD2)/vis_milk2 -I$(DEPS)/stb -I$(BUILD)/gen-md2
MD2_HEADERS := $(wildcard compat/*.h compat/win32/*.h md2/*.h host/*.h ../common/*.h) $(MD2)/vis_milk2/plugin.h $(MD2)/vis_milk2/pluginshell.h
MAC_MD2_OBJ := $(BUILD)/mac/md2obj
WIN_MD2_OBJ := $(BUILD)/win/md2obj
MD2_OBJS = $(addprefix $(1)/milkdrop/,$(addsuffix .o,$(MD2_SOURCES))) $(addprefix $(1)/port/,$(notdir $(MD2_PORT_SOURCES:.cpp=.o)))

.DELETE_ON_ERROR:
.PHONY: all mac win md2-mac md2-win clean
all: mac win
mac: $(BUILD)/mac/md3-render $(BUILD)/mac/milkdrop2/data/include.fx md2-mac
win: $(BUILD)/win/md3-render.exe $(BUILD)/win/milkdrop2/data/include.fx md2-win
md2-mac: $(BUILD)/mac/md2-render $(BUILD)/mac/milkdrop225c/data/include.fx
md2-win: $(BUILD)/win/md2-render.exe $(BUILD)/win/milkdrop225c/data/include.fx

$(BUILD)/gen/strings.inc: tools/strings.py $(MD3)/vis_milk2/plugin.rc $(MD3)/vis_milk2/resource.h
	@mkdir -p $(@D)
	python3 tools/strings.py $(MD3)/vis_milk2/plugin.rc $(MD3)/vis_milk2/resource.h > $@

$(BUILD)/%/milkdrop2/data/include.fx: $(wildcard $(MD3)/resources/Milkdrop2/data/*.fx)
	@mkdir -p $(BUILD)/$*/milkdrop2/data $(BUILD)/$*/milkdrop2/textures
	cp $(MD3)/resources/Milkdrop2/data/*.fx $(BUILD)/$*/milkdrop2/data/
	if [ -d "$(TEXTURES)" ]; then cp "$(TEXTURES)"/* $(BUILD)/$*/milkdrop2/textures/; fi

$(BUILD)/mac/libdxvk_d3d9.0.dylib: $(DEPS)/dxvk/build-mac/src/d3d9/libdxvk_d3d9.0.dylib
	@mkdir -p $(@D)
	cp $< $@
	ln -sf libdxvk_d3d9.0.dylib $(BUILD)/mac/libdxvk_d3d9.dylib

$(BUILD)/mac/md3-render: $(call MILKDROP_OBJS,$(MAC_OBJ)) $(call EVAL_OBJS,$(MAC_OBJ)) $(call PORT_OBJS,$(MAC_OBJ)) $(MAC_OBJ)/port/win32.o $(BUILD)/mac/libdxvk_d3d9.0.dylib $(DEPS)/prefix/lib/libvkd3d-shader.a
	$(MAC_CXX) -o $@ $(filter %.o,$^) $(MAC_LIBS)

$(BUILD)/win/md3-render.exe: $(call MILKDROP_OBJS,$(WIN_OBJ)) $(call EVAL_OBJS,$(WIN_OBJ)) $(call PORT_OBJS,$(WIN_OBJ)) $(WIN_VKD3D)/.libs/libvkd3d-shader.a
	$(WIN_CXX) -o $@ $(filter %.o,$^) $(WIN_LIBS)

$(MAC_OBJ)/milkdrop/%.o: $(MD3)/vis_milk2/%.cpp $(wildcard compat/*.h compat/win32/*.h) $(MD3)/vis_milk2/plugin.h $(MD3)/vis_milk2/pluginshell.h
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@

$(WIN_OBJ)/milkdrop/%.o: $(MD3)/vis_milk2/%.cpp $(wildcard compat/*.h) $(MD3)/vis_milk2/plugin.h $(MD3)/vis_milk2/pluginshell.h
	@mkdir -p $(@D)
	$(WIN_CXX) $(CXXFLAGS_COMMON) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@

$(MAC_OBJ)/eval/%.o: $(EVAL)/projectm-eval/%.c
	@mkdir -p $(@D)
	$(MAC_CC) $(CFLAGS_COMMON) -c $< -o $@
$(MAC_OBJ)/eval/%.o: $(EVAL)/projectm-eval/api/%.c
	@mkdir -p $(@D)
	$(MAC_CC) $(CFLAGS_COMMON) -c $< -o $@
$(MAC_OBJ)/eval/%.o: $(EVAL)/ns-eel2-shim/%.c
	@mkdir -p $(@D)
	$(MAC_CC) $(CFLAGS_COMMON) -c $< -o $@
$(WIN_OBJ)/eval/%.o: $(EVAL)/projectm-eval/%.c
	@mkdir -p $(@D)
	$(WIN_CC) $(CFLAGS_COMMON) -c $< -o $@
$(WIN_OBJ)/eval/%.o: $(EVAL)/projectm-eval/api/%.c
	@mkdir -p $(@D)
	$(WIN_CC) $(CFLAGS_COMMON) -c $< -o $@
$(WIN_OBJ)/eval/%.o: $(EVAL)/ns-eel2-shim/%.c
	@mkdir -p $(@D)
	$(WIN_CC) $(CFLAGS_COMMON) -c $< -o $@

$(MAC_OBJ)/port/runtime.o $(WIN_OBJ)/port/runtime.o: $(BUILD)/gen/strings.inc

$(MAC_OBJ)/port/%.o: compat/%.cpp $(wildcard compat/*.h compat/win32/*.h)
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) -DWIN32 -c $< -o $@
$(MAC_OBJ)/port/%.o: compat/win32/%.cpp $(wildcard compat/*.h compat/win32/*.h)
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) -c $< -o $@
$(MAC_OBJ)/port/%.o: d3dx/%.cpp $(wildcard compat/*.h compat/win32/*.h d3dx/*.h)
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) -c $< -o $@
$(MAC_OBJ)/port/%.o: host/%.cpp $(wildcard compat/*.h compat/win32/*.h host/*.h ../common/*.h)
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@
$(MAC_OBJ)/port/%.o: ../common/%.cpp ../common/%.h
	@mkdir -p $(@D)
	$(MAC_CXX) $(CXXFLAGS_COMMON) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@

$(WIN_OBJ)/port/%.o: compat/%.cpp $(wildcard compat/*.h)
	@mkdir -p $(@D)
	$(WIN_CXX) $(CXXFLAGS_COMMON) $(WIN_INCLUDES) -c $< -o $@
$(WIN_OBJ)/port/%.o: d3dx/%.cpp $(wildcard compat/*.h d3dx/*.h)
	@mkdir -p $(@D)
	$(WIN_CXX) $(CXXFLAGS_COMMON) $(WIN_INCLUDES) -c $< -o $@
$(WIN_OBJ)/port/%.o: host/%.cpp $(wildcard compat/*.h host/*.h ../common/*.h)
	@mkdir -p $(@D)
	$(WIN_CXX) $(CXXFLAGS_COMMON) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@
$(WIN_OBJ)/port/%.o: ../common/%.cpp ../common/%.h
	@mkdir -p $(@D)
	$(WIN_CXX) $(CXXFLAGS_COMMON) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@

$(BUILD)/gen-md2/strings.inc: tools/strings.py $(MD2)/vis_milk2/plugin.rc $(MD2)/vis_milk2/resource.h
	@mkdir -p $(@D)
	python3 tools/strings.py $(MD2)/vis_milk2/plugin.rc $(MD2)/vis_milk2/resource.h > $@

$(BUILD)/%/milkdrop225c/data/include.fx: $(wildcard md2/data/*.fx)
	@mkdir -p $(BUILD)/$*/milkdrop225c/data $(BUILD)/$*/milkdrop225c/textures
	cp md2/data/*.fx $(BUILD)/$*/milkdrop225c/data/
	if [ -d "$(TEXTURES)" ]; then cp "$(TEXTURES)"/* $(BUILD)/$*/milkdrop225c/textures/; fi

$(BUILD)/mac/md2-render: $(call MD2_OBJS,$(MAC_MD2_OBJ)) $(call EVAL_OBJS,$(MAC_OBJ)) $(addprefix $(MAC_OBJ)/port/,$(MD2_SHARED_OBJS) win32.o) $(BUILD)/mac/libdxvk_d3d9.0.dylib $(DEPS)/prefix/lib/libvkd3d-shader.a
	$(MAC_CXX) -o $@ $(filter %.o,$^) $(MAC_LIBS)

$(BUILD)/win/md2-render.exe: $(call MD2_OBJS,$(WIN_MD2_OBJ)) $(call EVAL_OBJS,$(WIN_OBJ)) $(addprefix $(WIN_OBJ)/port/,$(MD2_SHARED_OBJS)) $(WIN_VKD3D)/.libs/libvkd3d-shader.a
	$(WIN_CXX) -o $@ $(filter %.o,$^) $(WIN_LIBS)

$(MAC_MD2_OBJ)/milkdrop/%.o: $(MD2)/vis_milk2/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(MAC_CXX) $(MD2_CXXFLAGS) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@
$(WIN_MD2_OBJ)/milkdrop/%.o: $(MD2)/vis_milk2/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(WIN_CXX) $(MD2_CXXFLAGS) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@

$(MAC_MD2_OBJ)/port/runtime.o $(WIN_MD2_OBJ)/port/runtime.o: $(BUILD)/gen-md2/strings.inc

$(MAC_MD2_OBJ)/port/%.o: md2/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(MAC_CXX) $(MD2_CXXFLAGS) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@
$(MAC_MD2_OBJ)/port/%.o: compat/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(MAC_CXX) $(MD2_CXXFLAGS) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@
$(MAC_MD2_OBJ)/port/%.o: host/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(MAC_CXX) $(MD2_CXXFLAGS) $(MAC_INCLUDES) $(MILKDROP_FLAGS) -DWIN32 -c $< -o $@
$(WIN_MD2_OBJ)/port/%.o: md2/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(WIN_CXX) $(MD2_CXXFLAGS) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@
$(WIN_MD2_OBJ)/port/%.o: compat/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(WIN_CXX) $(MD2_CXXFLAGS) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@
$(WIN_MD2_OBJ)/port/%.o: host/%.cpp $(MD2_HEADERS)
	@mkdir -p $(@D)
	$(WIN_CXX) $(MD2_CXXFLAGS) $(WIN_INCLUDES) $(MILKDROP_FLAGS) -c $< -o $@

clean:
	rm -rf $(BUILD)
