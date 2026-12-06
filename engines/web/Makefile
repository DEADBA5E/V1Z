.SUFFIXES:
DEPS ?= /Users/noah/src/V1Z-deps
SPIKE ?= $(DEPS)/web-spike
VKD3D ?= $(DEPS)/vkd3d-dl/vkd3d-2.2
BUILD ?= $(SPIKE)/build

EMCC := emcc
EMXX := em++

VKD3D_SOURCES := $(wildcard $(VKD3D)/libs/vkd3d-shader/*.c) $(addprefix $(VKD3D)/libs/vkd3d-common/,debug.c memory.c string.c)
VKD3D_OBJS := $(addprefix $(BUILD)/vkd3d/,$(notdir $(VKD3D_SOURCES:.c=.o)))
VKD3D_CFLAGS := -O2 -std=gnu99 -w -DHAVE_CONFIG_H -DLIBVKD3D_SHADER_SOURCE -DVKD3D_DEBUG_ENV=VKD3D_SHADER_DEBUG \
	-Ivkd3d -I$(VKD3D)/include -I$(VKD3D)/include/private -I$(VKD3D)/libs/vkd3d-shader -isystem $(SPIKE)/include

MD := ../milkdrop
MD2 ?= $(DEPS)/md225c-port
EVAL ?= $(firstword $(wildcard $(CURDIR)/../../third_party/projectm/vendor/projectm-eval) /Users/noah/src/V1Z/third_party/projectm/vendor/projectm-eval)
DXVK_INCLUDE := $(DEPS)/dxvk/include/native

FLOAT_FLAGS := -O2 -ffp-contract=off -fno-fast-math
EVAL_SOURCES := $(addprefix $(EVAL)/projectm-eval/,Compiler.c Scanner.c CompileContext.c CompilerFunctions.c ExpressionTree.c MemoryBuffer.c \
	TreeFunctions.c TreeVariables.c api/projectm-eval.c) $(EVAL)/ns-eel2-shim/ns-eel.c
EVAL_CFLAGS := $(FLOAT_FLAGS) -O3 -DNDEBUG -DPRJM_F_SIZE=8 -DEEL_F_SIZE=8 -I$(EVAL) -I$(EVAL)/projectm-eval -I$(EVAL)/projectm-eval/api -w
MD2_SOURCES := plugin milkdropfs state utility support texmgr fft pluginshell menu
WEB_INCLUDES := -Ishim -I$(MD)/compat/win32 -I$(DXVK_INCLUDE)/windows -I$(DXVK_INCLUDE)/directx -I$(VKD3D)/include
MD2_CXXFLAGS := -std=c++17 $(FLOAT_FLAGS) -include $(MD)/md2/md2compat.h -DMD2_ENGINE -I$(MD)/compat -I$(MD)/md2 -I$(MD)/d3dx -I$(MD)/../common \
	-I$(MD2)/vis_milk2 -I$(DEPS)/stb -I$(BUILD)/gen -Id3d9 $(WEB_INCLUDES) -fms-extensions -Wno-address-of-temporary -w -DWIN32
D3D9_SOURCES := d3d9/device.cpp d3d9/record.cpp

OBJ := $(BUILD)/obj
MD2_OBJS := $(addprefix $(OBJ)/milkdrop/,$(addsuffix .o,$(MD2_SOURCES)))
EVAL_OBJS := $(addprefix $(OBJ)/eval/,$(notdir $(EVAL_SOURCES:.c=.o)))
PORT_OBJS := $(addprefix $(OBJ)/port/,dxcontext.o shell.o runtime.o win32.o d3dx9.o shader.o audio.o)
D3D9_OBJS := $(addprefix $(OBJ)/d3d9/,$(notdir $(D3D9_SOURCES:.cpp=.o)))
CORE_OBJS := $(MD2_OBJS) $(EVAL_OBJS) $(OBJ)/jit.o $(PORT_OBJS) $(D3D9_OBJS) $(BUILD)/libvkd3d-shader.a
JIT_FLAGS := -Wl,--wrap=projectm_eval_code_execute -Wl,--wrap=projectm_eval_code_destroy -sALLOW_TABLE_GROWTH=1
HEADERS := $(BUILD)/gen/stubs.h $(BUILD)/gen/strings.inc $(wildcard d3d9/*.h)

NODE_FLAGS := $(JIT_FLAGS) -sNODERAWFS=1 -sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=4MB -sEXIT_RUNTIME=1

.DELETE_ON_ERROR:
.PHONY: all clean
all: $(BUILD)/md2-record.js $(BUILD)/md2-web.js $(BUILD)/md2-live.js $(BUILD)/naga.wasm

WEB_FLAGS := $(JIT_FLAGS) -sENVIRONMENT=web -sMODULARIZE=1 -sEXPORT_ES6=1 -sEXPORT_NAME=createMd2 -sINVOKE_RUN=0 -sEXIT_RUNTIME=0 -sFORCE_FILESYSTEM=1 \
	-sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=4MB -sEXPORTED_RUNTIME_METHODS=FS,callMain,HEAPU8,HEAPU32,HEAPF32

$(BUILD)/md2-web.js: $(CORE_OBJS) $(OBJ)/host-web.o $(OBJ)/d3d9/webgpu.o
	$(EMXX) -O2 -o $@ $^ $(WEB_FLAGS)

$(BUILD)/md2-live.js: $(CORE_OBJS) $(OBJ)/live.o $(OBJ)/d3d9/webgpu.o
	$(EMXX) -O2 -o $@ $^ $(subst createMd2,createMd2Live,$(WEB_FLAGS)) -sEXPORTED_FUNCTIONS=_live_start,_live_load,_live_frame,_live_levels,_jit_enable,_malloc,_free -sEXPORTED_RUNTIME_METHODS=FS,ccall,HEAPU8,HEAPU32,HEAPF32,stringToNewUTF8

$(OBJ)/live.o: live.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -DWEB_WEBGPU -c $< -o $@

$(OBJ)/host-web.o: host.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -DWEB_WEBGPU -c $< -o $@

NAGA_WASM := $(BUILD)/naga-wasm/wasm32-unknown-unknown/release/naga_wasm.wasm
$(NAGA_WASM): naga-wasm/Cargo.toml naga-wasm/src/lib.rs
	cd naga-wasm && CARGO_TARGET_DIR=$(BUILD)/naga-wasm cargo build --release --target wasm32-unknown-unknown
$(BUILD)/naga.wasm: $(NAGA_WASM)
	$(dir $(shell which emcc))../libexec/binaryen/bin/wasm-opt -Oz --all-features $< -o $@

$(BUILD)/md2-record.js: $(CORE_OBJS) $(OBJ)/host.o
	$(EMXX) -O2 -o $@ $^ $(NODE_FLAGS)

$(BUILD)/gen/stubs.h: tools/stubs.py
	@mkdir -p $(@D)
	python3 tools/stubs.py $(DXVK_INCLUDE)/directx/d3d9.h IDirect3D9 IDirect3DDevice9 IDirect3DTexture9 IDirect3DSurface9 IDirect3DVolumeTexture9 \
		IDirect3DVertexDeclaration9 IDirect3DVertexShader9 IDirect3DPixelShader9 > $@

$(BUILD)/gen/strings.inc: $(MD)/tools/strings.py $(MD2)/vis_milk2/plugin.rc $(MD2)/vis_milk2/resource.h
	@mkdir -p $(@D)
	python3 $(MD)/tools/strings.py $(MD2)/vis_milk2/plugin.rc $(MD2)/vis_milk2/resource.h > $@

$(OBJ)/milkdrop/%.o: $(MD2)/vis_milk2/%.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/jit.o: jit.c
	@mkdir -p $(@D)
	$(EMCC) $(EVAL_CFLAGS) -c $< -o $@
$(OBJ)/eval/%.o: $(EVAL)/projectm-eval/%.c
	@mkdir -p $(@D)
	$(EMCC) $(EVAL_CFLAGS) -c $< -o $@
$(OBJ)/eval/%.o: $(EVAL)/projectm-eval/api/%.c
	@mkdir -p $(@D)
	$(EMCC) $(EVAL_CFLAGS) -c $< -o $@
$(OBJ)/eval/%.o: $(EVAL)/ns-eel2-shim/%.c
	@mkdir -p $(@D)
	$(EMCC) $(EVAL_CFLAGS) -c $< -o $@
$(OBJ)/port/%.o: $(MD)/md2/%.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/port/%.o: $(MD)/compat/%.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/port/win32.o: $(MD)/compat/win32/win32.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) -std=c++17 $(FLOAT_FLAGS) $(WEB_INCLUDES) -w -c $< -o $@
$(OBJ)/port/shader.o: $(MD)/d3dx/shader.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -DD3DXCompileShader=d3dx_compile_shader -c $< -o $@
$(OBJ)/port/d3dx9.o: $(MD)/d3dx/d3dx9.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/port/audio.o: $(MD)/../common/audio.cpp $(MD)/../common/audio.h
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/d3d9/%.o: d3d9/%.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@
$(OBJ)/host.o: host.cpp $(HEADERS)
	@mkdir -p $(@D)
	$(EMXX) $(MD2_CXXFLAGS) -c $< -o $@

$(BUILD)/libvkd3d-shader.a: $(VKD3D_OBJS)
	emar rcs $@ $^

$(BUILD)/vkd3d/%.o: $(VKD3D)/libs/vkd3d-shader/%.c vkd3d/config.h
	@mkdir -p $(@D)
	$(EMCC) $(VKD3D_CFLAGS) -c $< -o $@
$(BUILD)/vkd3d/%.o: $(VKD3D)/libs/vkd3d-common/%.c vkd3d/config.h
	@mkdir -p $(@D)
	$(EMCC) $(VKD3D_CFLAGS) -c $< -o $@

clean:
	rm -rf $(BUILD)
