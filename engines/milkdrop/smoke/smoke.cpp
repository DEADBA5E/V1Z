#ifdef _WIN32
#include <windows.h>
#include <d3dcompiler.h>
#else
#include <SDL3/SDL.h>
#endif
#include <d3d9.h>
#include <vkd3d_shader.h>

#include <cmath>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"

static std::string shaderFile;
static const char *pixelShader = R"(
sampler2D sampler_main : register(s0);
float4 tint;
float4 _c8;
void PS(float4 diffuse : COLOR, float2 uv : TEXCOORD0, out float4 result : COLOR0)
{
    float3 ret = tex2D(sampler_main, uv).rgb;
    float2 d = uv - 0.5;
    float ring = 0.5 + 0.5 * cos(length(d) * 40.0 - _c8.x * 6.2831853);
    ret = lerp(ret, tint.rgb, ring * tint.a);
    result = float4(ret, 1);
}
)";

struct Vertex {
    float x, y, z, rhw;
    DWORD color;
    float u, v;
};

static bool fail(const char *what, HRESULT hr) {
    std::fprintf(stderr, "%s failed: 0x%08x\n", what, unsigned(hr));
    return false;
}

static bool compile(std::vector<DWORD> &bytecode) {
    vkd3d_shader_hlsl_source_info hlsl = {};
    hlsl.type = VKD3D_SHADER_STRUCTURE_TYPE_HLSL_SOURCE_INFO;
    hlsl.entry_point = "PS";
    hlsl.profile = "ps_3_0";
    vkd3d_shader_compile_info info = {};
    info.type = VKD3D_SHADER_STRUCTURE_TYPE_COMPILE_INFO;
    info.next = &hlsl;
    info.source.code = pixelShader;
    info.source.size = std::strlen(pixelShader);
    info.source_type = VKD3D_SHADER_SOURCE_HLSL;
    info.target_type = VKD3D_SHADER_TARGET_D3D_BYTECODE;
    info.log_level = VKD3D_SHADER_LOG_WARNING;
    vkd3d_shader_code out = {};
    char *messages = nullptr;
    int rc = vkd3d_shader_compile(&info, &out, &messages);
    if (messages && *messages)
        std::fprintf(stderr, "%s", messages);
    vkd3d_shader_free_messages(messages);
    if (rc < 0)
        return false;
    bytecode.resize((out.size + 3) / 4);
    std::memcpy(bytecode.data(), out.code, out.size);
    vkd3d_shader_free_shader_code(&out);
    bool ctab = false;
    for (size_t i = 0; i + 1 < bytecode.size(); i++)
        if (bytecode[i] == 0x42415443)
            ctab = true;
    std::printf("vkd3d: %zu bytes of ps_3_0 bytecode, CTAB %s\n", bytecode.size() * 4, ctab ? "present" : "missing");
    return true;
}

#ifdef _WIN32
static void disassemble(const char *label, const std::vector<DWORD> &bytecode) {
    ID3DBlob *text = nullptr;
    if (SUCCEEDED(D3DDisassemble(bytecode.data(), bytecode.size() * 4, 0, nullptr, &text))) {
        std::printf("---- %s\n%.*s\n", label, int(text->GetBufferSize()), static_cast<const char *>(text->GetBufferPointer()));
        text->Release();
    }
}

static bool compileMicrosoft(std::vector<DWORD> &bytecode) {
    ID3DBlob *code = nullptr, *errors = nullptr;
    HRESULT hr = D3DCompile(pixelShader, std::strlen(pixelShader), nullptr, nullptr, nullptr, "PS", "ps_3_0", 0, 0, &code, &errors);
    if (errors) {
        std::fprintf(stderr, "%.*s", int(errors->GetBufferSize()), static_cast<const char *>(errors->GetBufferPointer()));
        errors->Release();
    }
    if (FAILED(hr))
        return false;
    bytecode.resize((code->GetBufferSize() + 3) / 4);
    std::memcpy(bytecode.data(), code->GetBufferPointer(), code->GetBufferSize());
    code->Release();
    return true;
}
#endif

int main(int argc, char **argv) {
    const char *output = argc > 1 ? argv[1] : "smoke.png";
    bool microsoft = argc > 2 && !std::strcmp(argv[2], "ms");
    if (argc > 3 && std::strcmp(argv[2], "bin")) {
        std::ifstream in(argv[3]);
        std::stringstream text;
        text << in.rdbuf();
        shaderFile = text.str();
        pixelShader = shaderFile.c_str();
    }
    const int width = 640, height = 360;
#ifdef _WIN32
    WNDCLASSA wc = {};
    wc.lpfnWndProc = DefWindowProcA;
    wc.hInstance = GetModuleHandleA(nullptr);
    wc.lpszClassName = "milkdrop-smoke";
    RegisterClassA(&wc);
    HWND window = CreateWindowA(wc.lpszClassName, "milkdrop-smoke", WS_OVERLAPPEDWINDOW, 0, 0, width, height, nullptr, nullptr, wc.hInstance, nullptr);
    if (!window) {
        std::fprintf(stderr, "CreateWindow failed: %lu\n", GetLastError());
        return 1;
    }
#else
    if (!SDL_Init(SDL_INIT_VIDEO)) {
        std::fprintf(stderr, "SDL_Init: %s\n", SDL_GetError());
        return 1;
    }
    SDL_Window *window = SDL_CreateWindow("milkdrop-smoke", width, height, SDL_WINDOW_VULKAN | SDL_WINDOW_HIDDEN);
    if (!window) {
        std::fprintf(stderr, "SDL_CreateWindow: %s\n", SDL_GetError());
        return 1;
    }
#endif
    IDirect3D9 *d3d = Direct3DCreate9(D3D_SDK_VERSION);
    if (!d3d)
        return fail("Direct3DCreate9", E_FAIL), 1;
    D3DADAPTER_IDENTIFIER9 id = {};
    d3d->GetAdapterIdentifier(D3DADAPTER_DEFAULT, 0, &id);
    std::printf("adapter: %s (%s)\n", id.Description, id.Driver);

    D3DPRESENT_PARAMETERS pp = {};
    pp.Windowed = TRUE;
    pp.SwapEffect = D3DSWAPEFFECT_DISCARD;
    pp.BackBufferWidth = width;
    pp.BackBufferHeight = height;
    pp.BackBufferFormat = D3DFMT_X8R8G8B8;
    pp.hDeviceWindow = reinterpret_cast<HWND>(window);
    IDirect3DDevice9 *device = nullptr;
    HRESULT hr = d3d->CreateDevice(D3DADAPTER_DEFAULT, D3DDEVTYPE_HAL, pp.hDeviceWindow, D3DCREATE_HARDWARE_VERTEXPROCESSING, &pp, &device);
    if (FAILED(hr))
        return fail("CreateDevice", hr), 1;

    std::vector<DWORD> bytecode;
    if (argc > 3 && !std::strcmp(argv[2], "bin")) {
        std::ifstream in(argv[3], std::ios::binary);
        std::string raw((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
        bytecode.resize(raw.size() / 4);
        std::memcpy(bytecode.data(), raw.data(), bytecode.size() * 4);
        IDirect3DPixelShader9 *probe = nullptr;
        hr = device->CreatePixelShader(bytecode.data(), &probe);
        std::printf("%s: CreatePixelShader 0x%08x\n", argv[3], unsigned(hr));
        return SUCCEEDED(hr) ? 0 : 2;
    }
    if (!compile(bytecode))
        return 1;
#ifdef _WIN32
    std::vector<DWORD> reference;
    if (compileMicrosoft(reference)) {
        disassemble("vkd3d", bytecode);
        disassemble("d3dcompiler_47", reference);
        if (FILE *f = std::fopen("vkd3d.bin", "wb")) { std::fwrite(bytecode.data(), 4, bytecode.size(), f); std::fclose(f); }
        if (FILE *f = std::fopen("ms.bin", "wb")) { std::fwrite(reference.data(), 4, reference.size(), f); std::fclose(f); }
        if (microsoft)
            bytecode = reference;
    }
#endif
    IDirect3DPixelShader9 *shader = nullptr;
    if (FAILED(hr = device->CreatePixelShader(bytecode.data(), &shader)))
        return fail("CreatePixelShader", hr), 1;

    IDirect3DTexture9 *source = nullptr;
    if (FAILED(hr = device->CreateTexture(256, 256, 1, 0, D3DFMT_A8R8G8B8, D3DPOOL_MANAGED, &source, nullptr)))
        return fail("CreateTexture", hr), 1;
    D3DLOCKED_RECT lr;
    source->LockRect(0, &lr, nullptr, 0);
    for (int y = 0; y < 256; y++) {
        auto *row = reinterpret_cast<DWORD *>(static_cast<BYTE *>(lr.pBits) + y * lr.Pitch);
        for (int x = 0; x < 256; x++)
            row[x] = 0xff000000 | (x << 16) | (y << 8) | (((x / 32 + y / 32) & 1) ? 0xc0 : 0x20);
    }
    source->UnlockRect(0);

    IDirect3DTexture9 *target = nullptr;
    if (FAILED(hr = device->CreateTexture(width, height, 1, D3DUSAGE_RENDERTARGET, D3DFMT_A8R8G8B8, D3DPOOL_DEFAULT, &target, nullptr)))
        return fail("CreateTexture(rt)", hr), 1;
    IDirect3DSurface9 *targetSurface = nullptr, *readback = nullptr;
    target->GetSurfaceLevel(0, &targetSurface);
    device->CreateOffscreenPlainSurface(width, height, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &readback, nullptr);

    Vertex quad[4] = {
        {-0.5f, -0.5f, 0, 1, 0xffffffff, 0, 0},
        {width - 0.5f, -0.5f, 0, 1, 0xffffffff, 1, 0},
        {-0.5f, height - 0.5f, 0, 1, 0xffffffff, 0, 1},
        {width - 0.5f, height - 0.5f, 0, 1, 0xffffffff, 1, 1},
    };
    device->SetRenderTarget(0, targetSurface);
    device->Clear(0, nullptr, D3DCLEAR_TARGET, 0xff000000, 1, 0);
    device->BeginScene();
    device->SetFVF(D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1);
    device->SetTexture(0, source);
    device->SetSamplerState(0, D3DSAMP_MINFILTER, D3DTEXF_LINEAR);
    device->SetSamplerState(0, D3DSAMP_MAGFILTER, D3DTEXF_LINEAR);
    device->SetRenderState(D3DRS_CULLMODE, D3DCULL_NONE);
    device->SetRenderState(D3DRS_LIGHTING, FALSE);
    device->SetPixelShader(shader);
    float tint[4] = {1.0f, 0.3f, 0.9f, 0.6f};
    float c8[4] = {0.25f, 0, 0, 0};
    device->SetPixelShaderConstantF(0, tint, 1);
    device->SetPixelShaderConstantF(1, c8, 1);
    if (FAILED(hr = device->DrawPrimitiveUP(D3DPT_TRIANGLESTRIP, 2, quad, sizeof(Vertex))))
        return fail("DrawPrimitiveUP", hr), 1;
    device->EndScene();
    if (FAILED(hr = device->GetRenderTargetData(targetSurface, readback)))
        return fail("GetRenderTargetData", hr), 1;

    readback->LockRect(&lr, nullptr, D3DLOCK_READONLY);
    std::vector<unsigned char> rgba(width * height * 4);
    for (int y = 0; y < height; y++) {
        auto *row = reinterpret_cast<DWORD *>(static_cast<BYTE *>(lr.pBits) + y * lr.Pitch);
        for (int x = 0; x < width; x++) {
            DWORD p = row[x];
            unsigned char *o = &rgba[(y * width + x) * 4];
            o[0] = (p >> 16) & 0xff;
            o[1] = (p >> 8) & 0xff;
            o[2] = p & 0xff;
            o[3] = 0xff;
        }
    }
    readback->UnlockRect();
    stbi_write_png(output, width, height, 4, rgba.data(), width * 4);
    const unsigned char *c = &rgba[(height / 2 * width + width / 2) * 4];
    std::printf("wrote %s, centre pixel %d,%d,%d\n", output, c[0], c[1], c[2]);

    readback->Release();
    targetSurface->Release();
    target->Release();
    source->Release();
    shader->Release();
    device->Release();
    d3d->Release();
#ifdef _WIN32
    DestroyWindow(window);
#else
    SDL_DestroyWindow(window);
    SDL_Quit();
#endif
    return 0;
}
