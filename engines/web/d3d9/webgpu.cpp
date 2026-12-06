#include "webgpu.h"
#include "record.h"

#include <d3dx9.h>
#include <emscripten.h>
#include <vkd3d_shader.h>

#include <cstring>

EM_JS(void, gpu_texture, (uint32_t id, int width, int height, int depth, int levels, int format, int renderTarget, int autoMips), {
    Module.gpu.texture(id, width, height, depth, levels, format, renderTarget, autoMips);
});
EM_JS(void, gpu_upload, (uint32_t id, int level, const void *data, int bytesPerRow, int width, int height, int depth), {
    Module.gpu.upload(id, level, data, bytesPerRow, width, height, depth);
});
EM_JS(int, gpu_shader, (uint32_t id, const void *spirv, int size), { return Module.gpu.shader(id, spirv, size); });
EM_JS(void, gpu_clear, (uint32_t id, uint32_t color), { Module.gpu.clear(id, color); });
EM_JS(void, gpu_draw, (const void *desc), { Module.gpu.draw(desc); });
EM_JS(void, gpu_present, (), { Module.gpu.present(); });
EM_JS(void, gpu_finish, (uint32_t id), { Module.gpu.finish(id); });

struct GpuStage {
    uint32_t texture;
    uint32_t sampler[6];
    uint32_t colorOp, colorArg1, colorArg2, alphaOp, alphaArg1, alphaArg2;
};

struct GpuDraw {
    uint32_t target, targetWidth, targetHeight, targetOpaque;
    float viewport[4];
    uint32_t topology, vertexLayout, stride, vertexCount;
    const void *vertices;
    const uint32_t *indices;
    uint32_t indexCount;
    uint32_t shader;
    uint32_t blendEnable, srcBlend, dstBlend, blendOp;
    uint32_t colorWrite, tfactor;
    uint32_t inputLocation[4];
    float matrix[16];
    const float *constants;
    GpuStage stages[8];
    const D3DVERTEXELEMENT9 *decl;
    uint32_t declCount;
};

static_assert(sizeof(GpuDraw) == 149 * 4, "GpuDraw layout is shared with gpu.js");

static uint32_t textureKey(Surface *s) {
    return s->container ? s->container->id : s->id;
}

static void ensureTexture(IDirect3DBaseTexture9 *base) {
    if (base->GetType() == D3DRTYPE_VOLUMETEXTURE) {
        auto *v = static_cast<VolumeTexture *>(base);
        if (!v->backend) {
            gpu_texture(v->id, v->desc.Width, v->desc.Height, v->desc.Depth, 1, v->desc.Format, 0, 0);
            v->backend = v;
        }
        return;
    }
    auto *t = static_cast<Texture *>(base);
    if (!t->backend) {
        const D3DSURFACE_DESC &d = t->levels[0]->desc;
        gpu_texture(t->id, d.Width, d.Height, 1, int(t->levels.size()), t->format, (t->usage & D3DUSAGE_RENDERTARGET) != 0, (t->usage & D3DUSAGE_AUTOGENMIPMAP) != 0);
        t->backend = t;
    }
}

static void ensureSurface(Surface *s) {
    if (s->container) {
        ensureTexture(s->container);
        return;
    }
    if (!s->backend) {
        gpu_texture(s->id, s->desc.Width, s->desc.Height, 1, 1, s->desc.Format, 1, 0);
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
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_FLOAT_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL, VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 32, 1}});
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_INT_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL, VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 33, 1}});
    bindings.push_back({VKD3D_SHADER_DESCRIPTOR_TYPE_CBV, 0, VKD3D_SHADER_D3DBC_BOOL_CONSTANT_REGISTER, VKD3D_SHADER_VISIBILITY_ALL, VKD3D_SHADER_BINDING_FLAG_BUFFER, {0, 34, 1}});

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

static PixelProgram *compile(Device &device, const std::vector<DWORD> &code) {
    std::vector<uint8_t> spirv;
    std::string messages;
    uint32_t id = device.nextId();
    if (!translate(code, spirv, messages) || !gpu_shader(id, spirv.data(), int(spirv.size()))) {
        fprintf(stderr, "md2-web: pixel shader translation failed: %s\n", messages.c_str());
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
    return p;
}

static PixelProgram failedProgram = {~0u, {}};

class WebGpu : public Recorder {
public:
    explicit WebGpu(bool notes) : notes(notes) {}

    void shaderCreated(Device &device, bool pixel, const std::vector<DWORD> &code, uint64_t hash) override {
        if (notes)
            Recorder::shaderCreated(device, pixel, code, hash);
    }

    void draw(Device &device, const DrawCall &call) override {
        if (notes)
            Recorder::draw(device, call);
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
        d.vertexLayout = s.decl ? 0 : s.fvf;
        d.decl = s.decl ? s.decl->elements.data() : nullptr;
        d.declCount = s.decl ? uint32_t(s.decl->elements.size()) : 0;
        d.stride = call.stride;
        d.vertexCount = call.vertexCount;
        d.vertices = call.vertices;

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

        for (int i = 0; i < 8; i++) {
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
            st.colorOp = s.tss[i][D3DTSS_COLOROP];
            st.colorArg1 = s.tss[i][D3DTSS_COLORARG1];
            st.colorArg2 = s.tss[i][D3DTSS_COLORARG2];
            st.alphaOp = s.tss[i][D3DTSS_ALPHAOP];
            st.alphaArg1 = s.tss[i][D3DTSS_ALPHAARG1];
            st.alphaArg2 = s.tss[i][D3DTSS_ALPHAARG2];
        }
        gpu_draw(&d);
    }

    void clear(Device &device, DWORD flags, D3DCOLOR color, float z) override {
        if (notes)
            Recorder::clear(device, flags, color, z);
        if (Surface *rt = device.state.rt[0]; rt && (flags & D3DCLEAR_TARGET)) {
            ensureSurface(rt);
            gpu_clear(textureKey(rt), rt->desc.Format == D3DFMT_X8R8G8B8 ? color | 0xFF000000 : color);
        }
    }

    void unlocked(Device &device, Surface *surface, DWORD flags) override {
        if (notes)
            Recorder::unlocked(device, surface, flags);
        if (surface->bits.empty() || (surface->desc.Pool != D3DPOOL_DEFAULT && surface->desc.Pool != D3DPOOL_MANAGED))
            return;
        ensureSurface(surface);
        gpu_upload(textureKey(surface), surface->level, surface->bits.data(), surface->pitch, surface->desc.Width, surface->desc.Height, 1);
    }

    void unlockedVolume(Device &device, VolumeTexture *volume) override {
        if (notes)
            Recorder::unlockedVolume(device, volume);
        ensureTexture(volume);
        gpu_upload(volume->id, 0, volume->bits.data(), volume->desc.Width * d3d9_bytes_per_pixel(volume->desc.Format), volume->desc.Width, volume->desc.Height,
                   volume->desc.Depth);
    }

    void present(Device &device) override {
        Recorder::present(device);
        gpu_present();
    }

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

    bool notes;
    std::vector<uint32_t> indices, fan;
    std::vector<uint8_t> points;
};

Backend *webgpu_backend(bool notes) {
    return new WebGpu(notes);
}

void webgpu_write_frame(Device *device, const char *) {
    ensureSurface(device->backBuffer);
    gpu_finish(device->backBuffer->id);
}
