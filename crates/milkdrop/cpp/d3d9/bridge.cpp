#include "bridge.h"
#include "device.h"

#include <d3dx9.h>
#include <vkd3d_shader.h>

#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

static void *gpu;
static std::atomic<bool> exiting;

void bridge_set_context(void *ctx) {
    gpu = ctx;
    static const int registered = std::atexit([] { exiting = true; });
    (void)registered;
}

int bridge_shaders_pending() {
    return gpu ? md_gpu_pending(gpu) : 0;
}

static uint32_t textureKey(Surface *s) {
    return s->container ? s->container->id : s->id;
}

static void ensureTexture(IDirect3DBaseTexture9 *base) {
    if (base->GetType() == D3DRTYPE_VOLUMETEXTURE) {
        auto *v = static_cast<VolumeTexture *>(base);
        if (!v->backend) {
            md_gpu_texture(gpu, v->id, v->desc.Width, v->desc.Height, v->desc.Depth, 1, v->desc.Format, 0, 0);
            v->backend = v;
        }
        return;
    }
    auto *t = static_cast<Texture *>(base);
    if (!t->backend) {
        const D3DSURFACE_DESC &d = t->levels[0]->desc;
        md_gpu_texture(gpu, t->id, d.Width, d.Height, 1, int(t->levels.size()), t->format, (t->usage & D3DUSAGE_RENDERTARGET) != 0,
                       (t->usage & D3DUSAGE_AUTOGENMIPMAP) != 0);
        t->backend = t;
    }
}

static void ensureSurface(Surface *s) {
    if (s->container) {
        ensureTexture(s->container);
        return;
    }
    if (!s->backend) {
        md_gpu_texture(gpu, s->id, s->desc.Width, s->desc.Height, 1, 1, s->desc.Format, 1, 0);
        s->backend = s;
    }
}

static std::vector<uint32_t> d3dbcInputs(const std::vector<DWORD> &code) {
    std::vector<uint32_t> out;
    for (size_t i = 1; i < code.size();) {
        DWORD tok = code[i], op = tok & 0xFFFF;
        if (op == 0xFFFF)
            break;
        if (op == 0xFFFE) {
            i += 1 + ((tok >> 16) & 0x7FFF);
            continue;
        }
        if (op == D3DSIO_DCL && i + 2 < code.size()) {
            DWORD reg = code[i + 2];
            DWORD type = ((reg >> 28) & 7) | ((reg >> 8) & 0x18);
            if (type == D3DSPR_INPUT)
                out.push_back((code[i + 1] & 0x1F) << 24 | ((code[i + 1] >> 16) & 0xF) << 16 | (reg & 0x7FF));
        }
        i += 1 + ((tok >> 24) & 0xF);
    }
    return out;
}

static bool translate(const std::vector<DWORD> &code, std::vector<uint8_t> &spirv, std::string &messages) {
    std::vector<vkd3d_shader_resource_binding> bindings;
    for (unsigned i = 0; i < 16; i++) {
        bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_SRV, 0, i, VKD3D_SHADER_VISIBILITY_ALL, VKD3D_SHADER_BINDING_FLAG_IMAGE, {0, 2 * i, 1}});
        bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_SAMPLER, 0, i, VKD3D_SHADER_VISIBILITY_ALL, 0, {0, 2 * i + 1, 1}});
    }
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_FLOAT_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL,
                        VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 32, 1}});
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_INT_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL,
                        VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 33, 1}});
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_BOOL_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL,
                        VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 34, 1}});

    vkd3d_shader_interface_info iface = {};
    iface.type = VKD3D_SHADER_STRUCTURE_TYPE_INTERFACE_INFO;
    iface.bindings = bindings.data();
    iface.binding_count = unsigned(bindings.size());

    vkd3d_shader_compile_info info = {};
    info.type = VKD3D_SHADER_STRUCTURE_TYPE_COMPILE_INFO;
    info.next = &iface;
    info.source.code = code.data();
    info.source.size = code.size() * 4;
    info.source_type = VKD3D_SHADER_SOURCE_D3D_BYTECODE;
    info.target_type = VKD3D_SHADER_TARGET_SPIRV_BINARY;
    info.log_level = VKD3D_SHADER_LOG_WARNING;

    vkd3d_shader_code out = {};
    char *log = nullptr;
    int rc = vkd3d_shader_compile(&info, &out, &log);
    if (log)
        messages = log;
    vkd3d_shader_free_messages(log);
    if (rc < 0)
        return false;
    spirv.assign(static_cast<const uint8_t *>(out.code), static_cast<const uint8_t *>(out.code) + out.size);
    vkd3d_shader_free_shader_code(&out);
    return true;
}

struct PixelProgram {
    uint32_t id;
    uint32_t inputLocation[4];
};

static PixelProgram failedProgram = {~0u, {}};

static PixelProgram *compile(Device &device, const std::vector<DWORD> &code) {
    std::vector<uint8_t> spirv;
    std::string messages;
    uint32_t id = device.nextId();
    if (!translate(code, spirv, messages)) {
        std::fprintf(stderr, "milkdrop: pixel shader translation failed: %s\n", messages.c_str());
        return nullptr;
    }
    auto *p = new PixelProgram{id, {~0u, ~0u, ~0u, ~0u}};
    for (uint32_t in : d3dbcInputs(code)) {
        uint32_t usage = in >> 24, index = (in >> 16) & 0xF, reg = in & 0xFFFF;
        if (usage == D3DDECLUSAGE_COLOR && index == 0)
            p->inputLocation[0] = reg;
        else if (usage == D3DDECLUSAGE_TEXCOORD && index < 3)
            p->inputLocation[1 + index] = reg;
    }
    if (!md_gpu_shader(gpu, id, spirv.data(), int(spirv.size()), p->inputLocation)) {
        delete p;
        return nullptr;
    }
    return p;
}

class Bridge : public Backend {
public:
    void shaderCreated(Device &, bool, const std::vector<DWORD> &, uint64_t) override {}
    void *pixelShader(Device &device, const std::vector<DWORD> &code) override {
        PixelProgram *p = compile(device, code);
        return p ? p : &failedProgram;
    }
    void textureReleased(uint32_t id) override {
        if (!exiting)
            md_gpu_release_texture(gpu, id);
    }
    void shaderReleased(void *shader) override {
        auto *p = static_cast<PixelProgram *>(shader);
        if (exiting || p == &failedProgram)
            return;
        md_gpu_release_shader(gpu, p->id);
        delete p;
    }
    void stretch(Device &, Surface *, const RECT *, Surface *, const RECT *, D3DTEXTUREFILTERTYPE) override { d3d9_note("unhandled", "StretchRect"); }
    void readback(Device &, Surface *, Surface *) override { d3d9_note("unhandled", "GetRenderTargetData"); }

    void draw(Device &device, const DrawCall &call) override {
        const DeviceState &s = device.state;
        Surface *rt = s.rt[0];
        if (!rt)
            return;
        ensureSurface(rt);

        GpuDraw d = {};
        d.target = textureKey(rt);
        d.targetWidth = rt->desc.Width;
        d.targetHeight = rt->desc.Height;
        d.targetOpaque = rt->desc.Format == D3DFMT_X8R8G8B8;
        d.viewport[0] = float(s.viewport.X);
        d.viewport[1] = float(s.viewport.Y);
        d.viewport[2] = float(s.viewport.Width);
        d.viewport[3] = float(s.viewport.Height);
        d.topology = call.type;
        d.fvf = s.decl ? 0 : s.fvf;
        d.decl = s.decl ? s.decl->elements.data() : nullptr;
        d.declCount = s.decl ? uint32_t(s.decl->elements.size()) : 0;
        d.stride = call.stride;
        d.vertexCount = call.vertexCount;
        d.vertices = static_cast<const uint8_t *>(call.vertices);

        D3DXMATRIX world(&s.transforms.at(D3DTS_WORLD)._11), view(&s.transforms.at(D3DTS_VIEW)._11), proj(&s.transforms.at(D3DTS_PROJECTION)._11);
        D3DXMATRIX wvp = world * view * proj;
        memcpy(d.matrix, &wvp._11, sizeof d.matrix);

        float pointSize;
        memcpy(&pointSize, &s.rs[D3DRS_POINTSIZE], 4);
        if (call.type == D3DPT_POINTLIST && pointSize > 1.0f && !call.indices && !s.decl && (s.fvf & D3DFVF_POSITION_MASK) == D3DFVF_XYZ)
            expandPoints(d, call, wvp, pointSize, s.viewport);

        indices.clear();
        if (call.indices) {
            for (UINT i = 0; i < call.indexCount; i++)
                indices.push_back(call.indexFormat == D3DFMT_INDEX16 ? static_cast<const uint16_t *>(call.indices)[i] : static_cast<const uint32_t *>(call.indices)[i]);
            if (call.type == D3DPT_TRIANGLEFAN) {
                fan.clear();
                for (size_t i = 1; i + 1 < indices.size(); i++)
                    fan.insert(fan.end(), {indices[0], indices[i], indices[i + 1]});
                indices.swap(fan);
                d.topology = D3DPT_TRIANGLELIST;
            }
        }
        d.indices = indices.empty() ? nullptr : indices.data();
        d.indexCount = uint32_t(indices.size());

        d.blendEnable = s.rs[D3DRS_ALPHABLENDENABLE];
        d.srcBlend = s.rs[D3DRS_SRCBLEND];
        d.dstBlend = s.rs[D3DRS_DESTBLEND];
        d.blendOp = s.rs[D3DRS_BLENDOP];
        d.colorWrite = s.rs[D3DRS_COLORWRITEENABLE];
        d.tfactor = s.rs[D3DRS_TEXTUREFACTOR];
        d.constants = &s.psF[0][0];

        for (int i = 0; i < 4; i++)
            d.inputLocation[i] = ~0u;
        if (s.ps) {
            if (!s.ps->backend) {
                PixelProgram *p = compile(device, s.ps->code);
                s.ps->backend = p ? p : &failedProgram;
            }
            auto *program = static_cast<PixelProgram *>(s.ps->backend);
            if (program == &failedProgram)
                return;
            d.shader = program->id;
            memcpy(d.inputLocation, program->inputLocation, sizeof d.inputLocation);
        }

        for (int i = 0; i < 16; i++) {
            GpuStage &st = d.stages[i];
            if (IDirect3DBaseTexture9 *t = s.textures[i]) {
                ensureTexture(t);
                st.texture = t->GetType() == D3DRTYPE_VOLUMETEXTURE ? static_cast<VolumeTexture *>(t)->id : static_cast<Texture *>(t)->id;
            }
            st.sampler[0] = s.ss[i][D3DSAMP_ADDRESSU];
            st.sampler[1] = s.ss[i][D3DSAMP_ADDRESSV];
            st.sampler[2] = s.ss[i][D3DSAMP_ADDRESSW];
            st.sampler[3] = s.ss[i][D3DSAMP_MAGFILTER];
            st.sampler[4] = s.ss[i][D3DSAMP_MINFILTER];
            st.sampler[5] = s.ss[i][D3DSAMP_MIPFILTER];
            if (i >= 8)
                continue;
            st.colorOp = s.tss[i][D3DTSS_COLOROP];
            st.colorArg1 = s.tss[i][D3DTSS_COLORARG1];
            st.colorArg2 = s.tss[i][D3DTSS_COLORARG2];
            st.alphaOp = s.tss[i][D3DTSS_ALPHAOP];
            st.alphaArg1 = s.tss[i][D3DTSS_ALPHAARG1];
            st.alphaArg2 = s.tss[i][D3DTSS_ALPHAARG2];
        }
        md_gpu_draw(gpu, &d);
    }

    void clear(Device &device, DWORD flags, D3DCOLOR color, float) override {
        if (Surface *rt = device.state.rt[0]; rt && (flags & D3DCLEAR_TARGET)) {
            ensureSurface(rt);
            md_gpu_clear(gpu, textureKey(rt), rt->desc.Format == D3DFMT_X8R8G8B8 ? color | 0xFF000000 : color);
        }
    }

    void unlocked(Device &, Surface *surface, DWORD) override {
        if (surface->bits.empty() || (surface->desc.Pool != D3DPOOL_DEFAULT && surface->desc.Pool != D3DPOOL_MANAGED))
            return;
        ensureSurface(surface);
        md_gpu_upload(gpu, textureKey(surface), surface->level, surface->bits.data(), surface->pitch, surface->desc.Width, surface->desc.Height, 1);
    }

    void unlockedVolume(Device &, VolumeTexture *volume) override {
        ensureTexture(volume);
        md_gpu_upload(gpu, volume->id, 0, volume->bits.data(), volume->desc.Width * d3d9_bytes_per_pixel(volume->desc.Format), volume->desc.Width,
                      volume->desc.Height, volume->desc.Depth);
    }

    void present(Device &) override { md_gpu_present(gpu); }

private:
    void expandPoints(GpuDraw &d, const DrawCall &call, const D3DXMATRIX &m, float size, const D3DVIEWPORT9 &vp) {
        float det = m._11 * m._22 - m._21 * m._12;
        if (det == 0)
            return;
        float hx = size / vp.Width, hy = size / vp.Height;
        const float corners[6][2] = {{-1, 1}, {1, 1}, {-1, -1}, {-1, -1}, {1, 1}, {1, -1}};
        points.resize(size_t(call.vertexCount) * 6 * call.stride);
        for (UINT i = 0; i < call.vertexCount; i++) {
            const uint8_t *src = static_cast<const uint8_t *>(call.vertices) + size_t(i) * call.stride;
            for (int c = 0; c < 6; c++) {
                uint8_t *dst = points.data() + (size_t(i) * 6 + c) * call.stride;
                memcpy(dst, src, call.stride);
                float dx = corners[c][0] * hx, dy = corners[c][1] * hy, pos[2];
                memcpy(pos, dst, 8);
                pos[0] += (m._22 * dx - m._21 * dy) / det;
                pos[1] += (m._11 * dy - m._12 * dx) / det;
                memcpy(dst, pos, 8);
            }
        }
        d.topology = D3DPT_TRIANGLELIST;
        d.vertices = points.data();
        d.vertexCount = call.vertexCount * 6;
    }

    std::vector<uint32_t> indices, fan;
    std::vector<uint8_t> points;
};

Backend *bridge_backend() {
    return new Bridge;
}

uint32_t bridge_backbuffer(Device *device) {
    ensureSurface(device->backBuffer);
    return device->backBuffer->id;
}
